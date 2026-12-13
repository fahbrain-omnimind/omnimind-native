#!/usr/bin/env python3
# SPDX-License-Identifier: CC-BY-NC-ND-4.0
"""Agrega /tmp/omnimind/run/*/metrics.json em metrics_aggregate.json.

Regras de honestidade:
  * serviço sem fonte/binário é reportado como ``absent`` — nunca inventamos
    métricas nem PID;
  * métricas existentes porém velhas viram ``stale`` (o valor bruto continua
    em ``reported_status``);
  * diretórios de métricas fora do manifesto aparecem em ``orphan_metrics``;
  * o arquivo agregado é escrito de forma atômica (tmp + os.replace).
"""

from __future__ import annotations

import argparse
import json
import os
import platform
import socket
import sys
import time
from datetime import datetime, timezone
from pathlib import Path

SCRIPT_DIR = Path(__file__).resolve().parent
sys.path.insert(0, str(SCRIPT_DIR))

from omnimind_runtime_manifest import DEFAULT_ROOT, load_manifest  # noqa: E402
from path_safety import (  # noqa: E402
    DATA_ROOT,
    DEFAULT_READ_ROOTS,
    DEFAULT_WRITE_ROOTS,
    UnsafePathError,
    read_regular_text,
    safe_directory_path,
    safe_output_path,
    temp_root,
)

AGGREGATE_READ_ROOTS: tuple[Path, ...] = (
    Path.cwd(),
    temp_root(),
    DATA_ROOT,
    Path("/proc/omnimind"),
    *DEFAULT_READ_ROOTS,
)
AGGREGATE_WRITE_ROOTS: tuple[Path, ...] = (
    Path.cwd(),
    temp_root(),
    DATA_ROOT,
    *DEFAULT_WRITE_ROOTS,
)
DEFAULT_RUN_ROOT = Path("/tmp/omnimind/run")

SCHEMA = "omnimind-runtime-aggregate/v1"
VALID_METRICS_STATUS = {"operational", "degraded", "simulated"}


def epoch_now() -> float:
    return time.time()


def iso(ts: float) -> str:
    return datetime.fromtimestamp(ts, tz=timezone.utc).isoformat()


def read_json(path: Path):
    # S8707: leitura via helper de raízes permitidas (O_NOFOLLOW + resolve).
    from path_safety import read_regular_text

    try:
        return json.loads(read_regular_text(path, AGGREGATE_READ_ROOTS)), None
    except (UnsafePathError, OSError, json.JSONDecodeError) as exc:
        return None, f"invalid: {exc}"


def read_pid(path: Path) -> int | None:
    try:
        raw = path.read_text(encoding="utf-8").strip()
    except OSError:
        return None
    if not raw.isdigit():
        return None
    return int(raw)


def pid_alive(pid: int | None) -> bool:
    if not pid or pid <= 0:
        return False
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    except PermissionError:
        return True
    return True


def find_binary(root: Path, name: str | None) -> Path | None:
    if not name:
        return None
    candidates: list[Path] = []
    bin_dir = os.environ.get("OMNIMIND_BIN_DIR")
    if bin_dir:
        candidates.append(Path(bin_dir) / name)
    target_dir = os.environ.get("OMNIMIND_TARGET_DIR")
    if target_dir:
        candidates += [Path(target_dir) / "release" / name, Path(target_dir) / "debug" / name]
    candidates += [root / "target" / "release" / name, root / "target" / "debug" / name]
    for cand in candidates:
        if cand.is_file() and os.access(cand, os.X_OK):
            return cand
    found = None
    for base in os.environ.get("PATH", "").split(os.pathsep):
        cand = Path(base) / name
        if cand.is_file() and os.access(cand, os.X_OK):
            found = cand
            break
    return found


def collect(manifest: dict, root: Path, run_root: Path, stale_after: float,
            known_run_ids: set[str] | None = None) -> dict:
    now = epoch_now()
    services: list[dict] = []
    run_ids = {c["run_id"] for c in manifest["crates"] if c.get("run_id")}
    if known_run_ids is None:
        known_run_ids = run_ids
    known_metric_files: set[Path] = set()

    for entry in manifest["crates"]:
        run_id = entry.get("run_id")
        kind = entry.get("kind")
        # O manifesto guarda caminhos canônicos em /tmp/omnimind/run. Quando o
        # operador usa --run-root (isolamento/teste), derivamos o caminho a
        # partir da raiz ativa, preservando o nome do arquivo.
        metrics_path = None
        db_path = None
        if run_id:
            if entry.get("metrics_path"):
                metrics_path = run_root / str(run_id) / Path(entry["metrics_path"]).name
            if entry.get("db_path"):
                db_path = run_root / str(run_id) / Path(entry["db_path"]).name
        if metrics_path:
            known_metric_files.add(metrics_path)

        item = {
            "run_id": run_id,
            "crate": entry["crate"],
            "service": entry.get("service"),
            "wave": entry.get("wave"),
            "owner": entry.get("owner"),
            "kind": kind,
            "manifest_status": entry.get("status"),
            "manifest_reason": entry.get("status_reason"),
            "state": None,
            "status": None,
            "reported_status": None,
            "reason": None,
            "pid": None,
            "pid_alive": False,
            "pid_file": None,
            "metrics_present": False,
            "metrics_fresh": False,
            "metrics_age_s": None,
            "metrics_error": None,
            "cycles_total": None,
            "cycles_ok": None,
            "cycles_failed": None,
            "last_success": None,
            "last_error": None,
            "started_at": None,
            "updated_at": None,
            "db_path": str(db_path) if db_path else None,
            "db_present": bool(db_path and db_path.is_file()),
            "source_present": (root / entry["binary_source"]).is_file() if entry.get("binary_source") else False,
            "binary_present": False,
            "binary_path": None,
            "domain": None,
            "degraded_reasons": [],
            "manifest_mismatch": None,
        }

        if kind == "binding" or entry.get("status") == "not_applicable":
            item.update(state="not_applicable", status="not_applicable", reason=entry.get("status_reason"))
            services.append(item)
            continue

        binary = find_binary(root, entry.get("binary"))
        item["binary_present"] = binary is not None
        item["binary_path"] = str(binary) if binary else None
        if entry.get("status") == "absent" and (item["binary_present"] or item["source_present"]):
            item["manifest_mismatch"] = "manifesto diz absent, mas fonte/binário existe; revalidar"

        service_dir = run_root / str(run_id)
        pid_file = service_dir / "service.pid"
        item["pid_file"] = str(pid_file)
        pid = read_pid(pid_file)
        alive = pid_alive(pid)
        item["pid"] = pid
        item["pid_alive"] = alive

        metrics = None
        metrics_err = None
        if metrics_path:
            metrics, metrics_err = read_json(metrics_path)
        item["metrics_error"] = metrics_err
        item["metrics_present"] = metrics is not None
        if metrics:
            updated = metrics.get("updated_at")
            if isinstance(updated, (int, float)):
                age = max(0.0, now - float(updated))
                item["metrics_age_s"] = round(age, 3)
                item["metrics_fresh"] = age <= stale_after
                item["updated_at"] = updated
            else:
                item["metrics_age_s"] = None
                item["metrics_fresh"] = False
                item["metrics_error"] = "metrics.json sem updated_at numérico"
            if item.get("started_at") is not None:
                item["started_at"] = item.get("started_at")
            for key in ("cycles_total", "cycles_ok", "cycles_failed", "last_success", "last_error"):
                item[key] = metrics.get(key)
            item["reported_status"] = metrics.get("status")
            item["domain"] = metrics.get("domain")
            if isinstance(item["domain"], dict):
                reasons = item["domain"].get("degraded_reasons")
                if isinstance(reasons, list):
                    item["degraded_reasons"] = [str(r) for r in reasons]
            if item["pid"] is None and isinstance(metrics.get("pid"), int):
                item["pid"] = metrics.get("pid")
                # O pid file pode ter sido removido por um supervisor externo
                # (systemd/supervisord): usa o PID publicado em metrics.json e
                # reavalia a vida do processo antes do state machine.
                item["pid_alive"] = pid_alive(item["pid"])
                alive = item["pid_alive"]

        reported = item["reported_status"]
        if reported is not None and reported not in VALID_METRICS_STATUS:
            item["metrics_error"] = f"status inválido em metrics.json: {reported!r}"

        # ---- state machine: realidade observada > status declarado ----
        pid_file_exists = pid_file.exists()
        if alive:
            if not item["metrics_present"]:
                state, status, reason = "running_no_metrics", "missing", "processo vivo, metrics.json ausente"
            elif not item["metrics_fresh"]:
                state, status, reason = "running_stale", "stale", f"metrics.json com {item['metrics_age_s']}s (> {stale_after:g}s)"
            elif reported in VALID_METRICS_STATUS:
                state, status, reason = "running", reported, None
                if reported == "degraded" and item["degraded_reasons"]:
                    reason = "degraded: " + "; ".join(item["degraded_reasons"])
            else:
                state, status, reason = "running", "invalid", str(item["metrics_error"])
        else:
            if pid_file_exists and pid:
                state, status = "stale_pid", "missing"
                reason = f"service.pid={pid} não está vivo; pid file obsoleto"
            elif item["metrics_present"]:
                state = "stopped"
                if reported in VALID_METRICS_STATUS:
                    status = "stopped"
                    reason = f"serviço parado; último status={reported}"
                    if item["metrics_age_s"] is not None:
                        reason += f", métricas com {item['metrics_age_s']}s"
                else:
                    status, reason = "invalid", str(item["metrics_error"])
            elif entry.get("status") == "absent" or not item["binary_present"]:
                state, status = "absent", "absent"
                if not item["source_present"] and not item["binary_present"]:
                    reason = "sem fonte de serviço e sem binário compilado"
                elif not item["binary_present"]:
                    reason = "fonte presente, binário não compilado"
                else:
                    reason = entry.get("status_reason")
            else:
                state, status, reason = "stopped", "missing", "sem processo e sem metrics.json"

        item["state"] = state
        item["status"] = status
        item["reason"] = reason
        if entry.get("status") == "absent" and state == "running":
            item["manifest_mismatch"] = "manifesto diz absent, mas há processo vivo"
        services.append(item)

    # métricas órfãs: diretórios que não correspondem a run_ids do manifesto
    orphans: list[dict] = []
    if run_root.is_dir():
        for metrics_file in sorted(run_root.glob("*/metrics.json")):
            if metrics_file in known_metric_files or metrics_file.parent.name in known_run_ids:
                continue
            data, err = read_json(metrics_file)
            orphans.append({
                "run_id": metrics_file.parent.name,
                "metrics_path": str(metrics_file),
                "metrics_present": data is not None,
                "metrics_error": err,
                "reported_status": (data or {}).get("status"),
                "updated_at": (data or {}).get("updated_at"),
                "pid": (data or {}).get("pid"),
            })

    counts_state: dict[str, int] = {}
    counts_status: dict[str, int] = {}
    for svc in services:
        counts_state[svc["state"]] = counts_state.get(svc["state"], 0) + 1
        counts_status[svc["status"]] = counts_status.get(svc["status"], 0) + 1

    return {
        "schema": SCHEMA,
        "generated_at": now,
        "generated_at_iso": iso(now),
        "run_root": str(run_root),
        "stale_after_s": stale_after,
        "host": {
            "hostname": socket.gethostname(),
            "platform": platform.platform(),
            "python": platform.python_version(),
        },
        "services_total": len(services),
        "services_with_metrics": sum(1 for s in services if s["metrics_present"]),
        "running": sum(1 for s in services if s["pid_alive"]),
        "counts_by_state": dict(sorted(counts_state.items())),
        "counts_by_status": dict(sorted(counts_status.items())),
        "services": services,
        "orphan_metrics": orphans,
    }


def render_table(agg: dict) -> str:
    rows = [("RUN_ID", "STATE", "STATUS", "AGE", "CYCLES", "PID", "DETAIL")]
    for svc in agg["services"]:
        age = "-" if svc["metrics_age_s"] is None else f"{svc['metrics_age_s']:.1f}s"
        cycles = "-" if svc["cycles_total"] is None else str(svc["cycles_total"])
        pid = "-" if svc["pid"] is None else (
            str(svc["pid"]) if svc["pid_alive"] else f"{svc['pid']}(dead)")
        reason = (svc["reason"] or "").replace("\n", " ")
        if len(reason) > 72:
            reason = reason[:69] + "..."
        rows.append((str(svc["run_id"] or "-"), str(svc["state"]), str(svc["status"]), age, cycles, pid, reason))
    widths = [max(len(r[i]) for r in rows) for i in range(6)]
    lines = []
    for idx, row in enumerate(rows):
        line = "  ".join(row[i].ljust(widths[i]) for i in range(6)) + "  " + row[6]
        lines.append(line)
        if idx == 0:
            lines.append("  ".join("-" * widths[i] for i in range(6)) + "  " + "-" * 20)
    lines.append("")
    lines.append(f"total={agg['services_total']} running={agg['running']} "
                 f"with_metrics={agg['services_with_metrics']} "
                 f"states={agg['counts_by_state']} status={agg['counts_by_status']}")
    if agg["orphan_metrics"]:
        names = [o["run_id"] for o in agg["orphan_metrics"]]
        shown = ", ".join(names[:5])
        if len(names) > 5:
            shown += f", ... (+{len(names) - 5})"
        lines.append(f"orphan_metrics={len(names)}: {shown}")
    return "\n".join(lines)


def write_atomic(path: Path, payload: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_name(path.name + f".tmp.{os.getpid()}")
    with tmp.open("w", encoding="utf-8") as fh:
        json.dump(payload, fh, ensure_ascii=False, indent=2, sort_keys=False)
        fh.write("\n")
        fh.flush()
        os.fsync(fh.fileno())
    os.replace(tmp, path)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Agregador de métricas do runtime omnimind")
    parser.add_argument("--root", default=str(DEFAULT_ROOT))
    parser.add_argument("--run-root", default=None)
    parser.add_argument("--out", default=None)
    parser.add_argument("--stale-after", type=float, default=30.0,
                        help="segundos até considerar metrics.json velho (default 30)")
    parser.add_argument("--no-write", action="store_true")
    parser.add_argument("--format", choices=("json", "table"), default="json")
    parser.add_argument("--pretty", action="store_true")
    parser.add_argument("--only", action="append", default=[],
                        help="limita a um run_id (repetível)")
    args = parser.parse_args(argv)

    root = Path(args.root).resolve()
    try:
        manifest = load_manifest(root)
    except (OSError, ValueError) as exc:
        print(f"erro ao ler manifesto: {exc}", file=sys.stderr)
        return 2

    if args.only:
        wanted = set(args.only)
        known = {c["run_id"] for c in manifest["crates"] if c.get("run_id")}
        unknown = wanted - known
        if unknown:
            print(f"run_id desconhecido: {', '.join(sorted(unknown))}", file=sys.stderr)
            return 2
        all_run_ids = {c["run_id"] for c in manifest["crates"] if c.get("run_id")}
        manifest = dict(manifest)
        manifest["crates"] = [c for c in manifest["crates"] if c.get("run_id") in wanted]
    else:
        all_run_ids = {c["run_id"] for c in manifest["crates"] if c.get("run_id")}

    run_root = Path(args.run_root).resolve() if args.run_root else DEFAULT_RUN_ROOT
    # S8707: a raiz de métricas é um argumento do operador — valida contra
    # raízes permitidas antes de qualquer glob/open (incluindo a checagem de
    # existência, para não vazar o motivo completo do erro).
    try:
        run_root = safe_directory_path(run_root, AGGREGATE_READ_ROOTS)
    except (UnsafePathError, FileNotFoundError) as exc:
        print(f"recusa: --run-root fora das raízes permitidas ou inseguro: {exc}", file=sys.stderr)
        return 2
    # S8707: destino do agregado validado antes de escrever (tmp + os.replace
    # acima também passam pela validação de raízes).
    out = Path(args.out) if args.out else run_root / "metrics_aggregate.json"
    try:
        out = safe_output_path(out, AGGREGATE_WRITE_ROOTS)
    except (UnsafePathError, FileNotFoundError) as exc:
        print(f"recusa: --out fora das raízes permitidas ou inseguro: {exc}", file=sys.stderr)
        return 2

    agg = collect(manifest, root, run_root, args.stale_after, known_run_ids=all_run_ids)
    agg["aggregate_path"] = str(out)

    if not args.no_write:
        write_atomic(out, agg)

    if args.format == "table":
        print(render_table(agg))
    else:
        if args.pretty:
            print(json.dumps(agg, ensure_ascii=False, indent=2))
        else:
            print(json.dumps(agg, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    sys.exit(main())
