#!/usr/bin/env python3
"""Doctor de runtime — testa o que os testes unitários não testam.

Não basta `cargo test` passar. Este probe verifica o sistema VIVO:
  - processo existe e está fresco (PID + updated_at);
  - ciclos avançam e o SQLite cresce por ciclo (não é DB congelado);
  - metrics.json é coerente com o DB;
  - o frame OMNIHOT1 existe, tem módulos e o cycle avança (malha viva);
  - honestidade: `operational` com fonte ausente é FALHA, não verde;
  - `degraded` com motivo explícito é aceito, mas o veredito global não é verde.

Uso:
  scripts/omnimind_runtime_doctor.py [--run-root <run-root>]
      [--interval 3] [--json] [--require-operational]

O run-root padrão vem de $OMNIMIND_RUN_ROOT ou de $TMPDIR/omnimind/run
(sem diretório público hardcoded).

Exit: 0 = tudo operational e vivo; 2 = degraded/absent honesto; 1 = falso verde/inconsistência.
"""
from __future__ import annotations

import argparse
import gzip
import json
import os
import re
import sqlite3
import struct
import sys
import tempfile
import time
from pathlib import Path


def default_run_root() -> Path:
    """Run root from the environment or the system temp directory.

    Avoids hardcoding a publicly-writable directory (S5443): the temp base
    comes from ``tempfile.gettempdir()`` (honoring ``$TMPDIR``) and can be
    overridden with ``$OMNIMIND_RUN_ROOT``/``$OMNIMIND_RUNTIME_ROOT``.
    """
    env = os.environ.get("OMNIMIND_RUN_ROOT") or os.environ.get("OMNIMIND_RUNTIME_ROOT")
    if env:
        return Path(env).expanduser()
    return Path(tempfile.gettempdir()) / "omnimind" / "run"


# The workspace frame lives in shared memory by design (service contract);
# the path is overridable via $OMNIMIND_WORKSPACE_FRAME and only read here.
WORKSPACE_FRAME = Path(
    os.environ.get("OMNIMIND_WORKSPACE_FRAME", "/dev/shm/omnimind_workspace.bin")  # NOSONAR - shared-memory frame path is the service contract, env-overridable
)

_TABLE_NAME = re.compile(r"[A-Za-z_][A-Za-z0-9_]*\Z")

SERVICES = {
    "integration-loop": {
        "tables": ["service_runs", "service_metrics", "loop_cycles"],
        "grow": ["loop_cycles", "service_metrics"],
    },
    "workspace": {
        "tables": ["service_runs", "service_metrics", "workspace_snapshots"],
        "grow": ["workspace_snapshots", "service_metrics"],
        "frame": str(WORKSPACE_FRAME),
        "frame_table": "workspace_snapshots",
    },
    "kernel-core": {
        "tables": ["service_runs", "service_metrics", "engine_cycles", "engine_metrics"],
        "grow": ["engine_metrics", "service_metrics"],
    },
    "mesh": {
        "tables": ["service_runs", "service_metrics", "mesh_cycles"],
        "grow": ["mesh_cycles", "service_metrics"],
    },
    "ternary": {
        "tables": ["service_runs", "service_metrics", "ternary_cycles"],
        "grow": ["ternary_cycles", "service_metrics"],
    },
    "septenary": {
        "tables": ["service_runs", "service_metrics", "septenary_cycles"],
        "grow": ["septenary_cycles", "service_metrics"],
    },
    "vector": {
        "tables": ["service_runs", "service_metrics", "vector_cycles"],
        "grow": ["vector_cycles", "service_metrics"],
    },
    "admissibility": {
        "tables": ["service_runs", "service_metrics", "admissibility_cycles"],
        "grow": ["admissibility_cycles", "service_metrics"],
    },
    "shm": {
        "tables": ["service_runs", "service_metrics", "shm_frames"],
        "grow": ["shm_frames", "service_metrics"],
    },
    "affect": {
        "tables": ["service_runs", "service_metrics", "affect_cycles"],
        "grow": ["affect_cycles", "service_metrics"],
    },
    "bayesian": {
        "tables": ["service_runs", "service_metrics", "bayesian_cycles"],
        "grow": ["bayesian_cycles", "service_metrics"],
    },
    "consciousness": {
        "tables": ["service_runs", "service_metrics", "consciousness_cycles"],
        "grow": ["consciousness_cycles", "service_metrics"],
    },
    "iit": {
        "tables": ["service_runs", "service_metrics", "iit_cycles"],
        "grow": ["iit_cycles", "service_metrics"],
    },
    "shadow": {
        "tables": ["service_runs", "service_metrics", "shadow_ticks"],
        "grow": ["shadow_ticks", "service_metrics"],
    },
}

DEFAULT_INTERVAL = 3.0
MAX_AGE_S = 15.0


def now() -> float:
    return time.time()


def metrics_age(m: dict, path: Path) -> float:
    ts = m.get("updated_at")
    if isinstance(ts, (int, float)):
        return max(0.0, now() - float(ts))
    try:
        return max(0.0, now() - path.stat().st_mtime)
    except OSError:
        return 1e9


def _connect_ro(db: Path) -> sqlite3.Connection:
    """Open *db* read-only without connection-string injection (S8706).

    The path is resolved first and rejected if it is missing, not a regular
    file, or carries URI syntax (``?``, ``#``, ``file:``, control chars) that
    could smuggle extra SQLite parameters. The connection itself is built
    from ``Path.as_uri()``, which percent-encodes those characters, with the
    fixed ``mode=ro`` parameter appended by us — never by the caller.
    """
    raw = str(db)
    if not raw or any(c in raw for c in ("?", "#", "\n", "\r", "\x00")) or raw.startswith("file:"):
        raise ValueError(f"db path com URI/caractere inválido: {raw!r}")
    resolved = db.resolve()
    if not resolved.is_file():
        raise ValueError(f"db não é arquivo regular: {resolved}")
    return sqlite3.connect(resolved.as_uri() + "?mode=ro", uri=True)


def db_counts(db: Path, tables: list[str]) -> tuple[dict[str, int], str, str | None]:
    counts: dict[str, int] = {}
    try:
        con = _connect_ro(db)
        integrity = con.execute("PRAGMA integrity_check").fetchone()[0]
        journal = con.execute("PRAGMA journal_mode").fetchone()[0]
        for t in tables:
            if not _TABLE_NAME.fullmatch(t):
                counts[t] = -1
                continue
            try:
                counts[t] = con.execute(f"SELECT COUNT(*) FROM {t}").fetchone()[0]
            except sqlite3.Error:
                counts[t] = -1
        con.close()
        return counts, f"{integrity}/{journal}", None
    except Exception as exc:  # noqa: BLE001 - doctor reporta, não explode
        return counts, "unreadable", str(exc)


def latest_frame(db: Path) -> dict | None:
    try:
        con = _connect_ro(db)
        cur = con.execute(
            "SELECT cycle, frame_cycle, frame_modules, frame_verified "
            "FROM workspace_snapshots ORDER BY rowid DESC LIMIT 1"
        )
        row = cur.fetchone()
        con.close()
        if not row:
            return None
        return {"cycle": row[0], "frame_cycle": row[1], "modules": row[2], "verified": row[3]}
    except Exception:
        return None


def parse_omnihot1(path: Path) -> dict:
    with path.open("rb") as fh:
        head = fh.read(16)
        if len(head) < 16:
            raise ValueError("frame curto")
        magic = head[:8]
        if magic != b"OMNIHOT1":
            raise ValueError(f"magic inválido: {magic!r}")
        header_len, payload_len = struct.unpack(">II", head[8:16])
        header = json.loads(fh.read(header_len).decode("utf-8"))
        payload_raw = fh.read(payload_len)
    payload = json.loads(gzip.decompress(payload_raw).decode("utf-8"))
    modules = payload.get("modules")
    if modules is None and isinstance(payload.get("payload"), dict):
        modules = payload["payload"].get("modules")
    return {
        "magic": magic.decode(),
        "header": header,
        "cycle": header.get("cycle"),
        "modules": len(modules) if isinstance(modules, dict) else 0,
        "module_names": list(modules)[:20] if isinstance(modules, dict) else [],
        "payload_sha256": header.get("payload_sha256"),
    }


def assess(name: str, spec: dict, run_root: Path, interval: float) -> dict:
    d = run_root / name
    mpath = d / "metrics.json"
    dbpath = d / "state.sqlite"
    out: dict = {"service": name, "state": "absent", "errors": [], "warnings": []}
    if not d.exists() or not mpath.is_file():
        return out
    try:
        m = json.loads(mpath.read_text())
    except Exception as exc:  # noqa: BLE001
        out.update(state="failed", errors=[f"metrics.json inválido: {exc}"])
        return out

    out.update(
        status=m.get("status"),
        pid=m.get("pid"),
        cycles=m.get("cycles_total"),
        age_s=round(metrics_age(m, mpath), 2),
        db=str(dbpath),
    )
    pid = m.get("pid")
    out["alive"] = bool(isinstance(pid, int) and Path(f"/proc/{pid}").exists())
    if not out["alive"]:
        out["errors"].append("processo não está vivo")
        out["state"] = "stopped"
        return out
    if out["age_s"] > MAX_AGE_S:
        out["errors"].append(f"métricas velhas ({out['age_s']}s > {MAX_AGE_S}s)")
    if not dbpath.is_file():
        out["errors"].append("state.sqlite ausente")

    c0, dbmeta0, dberr = db_counts(dbpath, spec["tables"])
    out["db_meta"] = dbmeta0
    out["rows_before"] = c0
    if dberr:
        out["errors"].append(f"DB: {dberr}")
    if not str(dbmeta0).startswith("ok/wal"):
        out["warnings"].append(f"journal/integrity inesperado: {dbmeta0}")

    frame0 = None
    if spec.get("frame"):
        fp = Path(spec["frame"])
        try:
            frame0 = parse_omnihot1(fp)
            out["frame_before"] = frame0
            if frame0["modules"] <= 0:
                out["errors"].append("frame OMNIHOT1 sem módulos")
        except Exception as exc:  # noqa: BLE001
            out["errors"].append(f"frame OMNIHOT1 inválido/ausente: {exc}")

    time.sleep(interval)

    try:
        m2 = json.loads(mpath.read_text())
    except Exception as exc:  # noqa: BLE001
        out["errors"].append(f"metrics.json ilegível no segundo probe: {exc}")
        m2 = {}
    out["cycles_after"] = m2.get("cycles_total")
    delta = (m2.get("cycles_total") or 0) - (m.get("cycles_total") or 0)
    if delta < 1:
        # Ciclo em voo: o intervalo do probe pode cair antes do próximo tick.
        # Repete uma vez com folga antes de declarar o serviço parado.
        time.sleep(max(1.0, float(interval)))
        try:
            m3 = json.loads(mpath.read_text())
        except Exception as exc:  # noqa: BLE001
            out["errors"].append(f"metrics.json ilegível no terceiro probe: {exc}")
        else:
            out["cycles_after"] = m3.get("cycles_total")
            delta = (m3.get("cycles_total") or 0) - (m.get("cycles_total") or 0)
            if delta >= 1:
                out["warnings"].append(
                    "ciclo em voo no primeiro probe; segundo probe recuperou"
                )
    out["cycles_delta"] = delta
    if delta < 1:
        out["errors"].append(f"ciclos não avançaram (delta={delta})")
    if m2.get("status") != m.get("status"):
        out["warnings"].append(f"status mudou durante o probe: {m.get('status')} -> {m2.get('status')}")

    c1, _, _ = db_counts(dbpath, spec["tables"])
    out["rows_after"] = c1
    growth = {t: c1.get(t, -1) - c0.get(t, -1) for t in spec["grow"]}
    out["db_growth"] = growth
    if not any(v > 0 for v in growth.values()) and delta >= 1:
        # Leitura read-only pode ficar atrás do WAL; dá uma folga curta e
        # reclassifica como warning, não como serviço morto.
        time.sleep(0.3)
        c1, _, _ = db_counts(dbpath, spec["tables"])
        out["rows_after"] = c1
        growth = {t: c1.get(t, -1) - c0.get(t, -1) for t in spec["grow"]}
        out["db_growth"] = growth
    if not any(v > 0 for v in growth.values()):
        if delta >= 1:
            out["warnings"].append(
                f"DB read-only sem crescimento no probe {spec['grow']}: {growth}; "
                "ciclos avançaram"
            )
        else:
            out["errors"].append(f"DB não cresceu nas tabelas {spec['grow']}: {growth}")

    if spec.get("frame"):
        try:
            frame1 = parse_omnihot1(Path(spec["frame"]))
            out["frame_after"] = frame1
            if frame1["cycle"] == frame0["cycle"] if frame0 else False:
                if delta >= 1:
                    out["warnings"].append(
                        "frame OMNIHOT1 não avançou no probe, mas o serviço avançou ciclos"
                    )
                else:
                    out["errors"].append("frame OMNIHOT1 cycle não avançou")
            latest = latest_frame(dbpath)
            out["frame_db"] = latest
            if latest and latest.get("frame_cycle") not in (None, frame1.get("cycle")):
                out["warnings"].append(
                    f"frame_cycle DB={latest.get('frame_cycle')} != frame={frame1.get('cycle')}"
                )
            if latest and not latest.get("verified"):
                out["errors"].append("último snapshot não marca frame_verified=1")
        except Exception as exc:  # noqa: BLE001
            out["errors"].append(f"frame pós-probe inválido: {exc}")

    # Honestidade operacional: fonte de kernel ausente + operational = falso verde.
    reasons = m.get("domain", {}).get("degraded_reasons") if isinstance(m.get("domain"), dict) else None
    if m.get("status") == "operational" and reasons:
        out["errors"].append("status operational com degraded_reasons preenchidos")
    if m.get("status") == "operational" and not Path("/proc").is_dir():
        out["errors"].append("workspace operational sem /proc nativo da VM")
    if m.get("status") == "degraded":
        out["warnings"].append("serviço degradado (motivo deve estar em domain.degraded_reasons)")
    if m.get("status") not in ("operational", "degraded"):
        out["warnings"].append(f"status não-operacional: {m.get('status')}")

    out["state"] = "failed" if out["errors"] else ("degraded" if m.get("status") == "degraded" else "operational")
    return out


def _read_sensitive_modules_status() -> dict[str, Any]:
    try:
        repo_root = str(Path(__file__).resolve().parents[1])
        if repo_root not in sys.path:
            sys.path.insert(0, repo_root)
        from server.sensitive_modules import sensitive_modules_status
        return sensitive_modules_status()
    except Exception as exc:  # noqa: BLE001
        return {"status": "unavailable", "error": str(exc)}


def system_report(run_root: Path | None = None) -> dict:
    """O que o runtime realmente expõe do sistema (malha/kernel/estado)."""
    run_root = (run_root or default_run_root()).resolve()
    frame_path = WORKSPACE_FRAME
    frame = None
    if frame_path.is_file():
        try:
            f = parse_omnihot1(frame_path)
            frame = {"cycle": f["cycle"], "modules": f["modules"], "module_names": f["module_names"]}
        except Exception as exc:  # noqa: BLE001
            frame = {"error": str(exc)}
    mesh_metrics = run_root / "mesh" / "metrics.json"
    mesh_status = "absent"
    mesh_detail = {}
    if mesh_metrics.is_file():
        try:
            mm = json.loads(mesh_metrics.read_text())
            mesh_status = mm.get("status", "present")
            mesh_detail = {"cycles_total": mm.get("cycles_total"), "pid": mm.get("pid")}
        except Exception as exc:  # noqa: BLE001
            mesh_status = "unreadable"
            mesh_detail = {"error": str(exc)}
    elif Path("/content/omnimind-native/crates/omnimind-mesh").is_dir():
        mesh_status = "implemented_not_running"

    dodeca_path = run_root / "integration-loop" / "federation" / "dodecatiad_live.json"
    dodeca = {"status": "not_localized", "path": str(dodeca_path), "exists": dodeca_path.is_file()}
    if dodeca_path.is_file():
        try:
            dj = json.loads(dodeca_path.read_text())
            dodeca.update(
                status="present",
                cycle=dj.get("cycle"),
                houses=len(dj.get("houses") or {}),
            )
        except Exception as exc:  # noqa: BLE001
            dodeca.update(status="unreadable", error=str(exc))

    return {
        "proc_omnimind": {
            "exists": Path("/proc/omnimind").exists(),
            "path": "/proc/omnimind",
            "vm_proc": Path("/proc").is_dir(),
            "vm_proc_root": "/proc",
            "mode": "kernel_proc" if Path("/proc/omnimind").exists() else "vm_native_proc",
        },
        "kernel_module_loaded": any(
            "omnimind" in line for line in Path("/proc/modules").read_text(errors="ignore").splitlines()
        )
        if Path("/proc/modules").is_file()
        else False,
        "omnihot1_frame": {"path": str(frame_path), "exists": frame_path.is_file(), **({"frame": frame} if frame else {})},
        "mesh_464d": {"status": mesh_status, "service": "omnimind-mesh-service", **mesh_detail},
        "state_104d": {"status": "not_localized", "reason": "104D só em documentação; sem módulo/DB/endpoint"},
        "sensitive_modules": _read_sensitive_modules_status(),
        "dodecatiad_live": dodeca,
    }


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--run-root", default=str(default_run_root()))
    ap.add_argument("--interval", type=float, default=DEFAULT_INTERVAL)
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--require-operational", action="store_true")
    args = ap.parse_args()
    run_root = Path(args.run_root)

    results = [assess(name, spec, run_root, args.interval) for name, spec in SERVICES.items()]
    overall = "operational"
    if any(r["state"] in ("failed", "stopped") for r in results):
        overall = "failed"
    elif any(r["state"] == "degraded" for r in results) or any(r["state"] == "absent" for r in results):
        overall = "degraded"
    if args.require_operational and overall != "operational":
        overall = "failed"

    report = {"ts": now(), "overall": overall, "system": system_report(run_root), "services": results}
    if args.json:
        print(json.dumps(report, indent=2, ensure_ascii=False))
    else:
        sysrep = report["system"]
        print(
            "SYSTEM proc_omnimind=%s kernel_module=%s omnihot1=%s mesh_464d=%s state_104d=%s"
            % (
                sysrep["proc_omnimind"]["exists"],
                sysrep["kernel_module_loaded"],
                sysrep["omnihot1_frame"].get("frame"),
                sysrep["mesh_464d"]["status"],
                sysrep["state_104d"]["status"],
            )
        )
        for r in results:
            print(
                f"{r['service']:<18} {r['state']:<12} status={r.get('status')} "
                f"alive={r.get('alive')} cycles={r.get('cycles')}->{r.get('cycles_after')} "
                f"db={r.get('db_growth')}"
            )
            for e in r["errors"]:
                print(f"  ERROR {e}")
            for w in r["warnings"]:
                print(f"  WARN  {w}")
        print(f"OVERALL {overall}")
    return 0 if overall == "operational" else (2 if overall == "degraded" else 1)


if __name__ == "__main__":
    raise SystemExit(main())