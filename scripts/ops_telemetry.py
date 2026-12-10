#!/usr/bin/env python3
"""Collect read-only operational telemetry: PIDs, memory, GPU, NPZ, backup and feedback.

The Erika API exposes token counts and MPS/motor metrics, not raw prompts or
responses. This collector therefore stores hashes-free operational fields:
PIDs/RSS/VSZ/CPU, GPU usage, NPZ counts, backup report status, recent
activation metrics and optional probe latency/usage. It never reads secrets
or stores prompt/response text.
"""
from __future__ import annotations

import argparse
import json
import os
import shutil
import socket
import subprocess
import sys
import time
import urllib.error
import urllib.request
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

DEFAULT_ACTIVATION_LOG = Path("/tmp/omnimind/erika27b_90k/activations.jsonl")
DEFAULT_NPZ_ACTIVE = Path("/tmp/omnimind/erika27b_90k/vectors")
DEFAULT_NPZ_ARCHIVE = Path("/tmp/omnimind/erika27b_90k/archive_npz/activation_vectors")
DEFAULT_NPZ_ANALYSIS = Path("/tmp/omnimind/npz_analysis/npz_archive_summary.json")
DEFAULT_BACKUP_REPORTS = Path("/tmp/omnimind/omnimind_backups/reports")
DEFAULT_OUT = Path("/tmp/omnimind/ops_telemetry")


def _utcnow() -> str:
    return datetime.now(UTC).isoformat(timespec="seconds")


def _http_json(url: str, timeout: float = 3.0) -> dict[str, Any]:
    request = urllib.request.Request(url, headers={"Accept": "application/json"})
    with urllib.request.urlopen(request, timeout=timeout) as response:
        raw = response.read()
    return json.loads(raw.decode("utf-8"))


def _process_snapshot(patterns: tuple[str, ...]) -> list[dict[str, Any]]:
    try:
        output = subprocess.check_output(
            ["ps", "-eo", "pid,ppid,rss,vsz,pcpu,etime,args"],
            text=True,
            stderr=subprocess.DEVNULL,
            timeout=5,
        )
    except (OSError, subprocess.SubprocessError):
        return []
    rows: list[dict[str, Any]] = []
    for line in output.splitlines()[1:]:
        if not any(pattern.lower() in line.lower() for pattern in patterns):
            continue
        parts = line.strip().split(None, 6)
        if len(parts) < 7:
            continue
        try:
            pid = int(parts[0])
            ppid = int(parts[1])
            rss_kb = int(parts[2])
            vsz_kb = int(parts[3])
        except ValueError:
            continue
        rows.append(
            {
                "pid": pid,
                "ppid": ppid,
                "rss_mb": round(rss_kb / 1024, 1),
                "vsz_mb": round(vsz_kb / 1024, 1),
                "cpu_percent": float(parts[4]),
                "elapsed": parts[5],
                "args": parts[6][:500],
            }
        )
    return rows


def _gpu_snapshot() -> dict[str, Any] | None:
    try:
        output = subprocess.check_output(
            [
                "nvidia-smi",
                "--query-gpu=index,name,memory.used,memory.total,utilization.gpu,power.draw,temperature.gpu",
                "--format=csv,noheader,nounits",
            ],
            text=True,
            stderr=subprocess.DEVNULL,
            timeout=5,
        )
    except (OSError, subprocess.SubprocessError):
        return None
    gpus = []
    for line in output.splitlines():
        parts = [part.strip() for part in line.split(",")]
        if len(parts) < 7:
            continue
        try:
            gpus.append(
                {
                    "index": int(parts[0]),
                    "name": parts[1],
                    "memory_used_mb": int(float(parts[2])),
                    "memory_total_mb": int(float(parts[3])),
                    "utilization_percent": int(float(parts[4])),
                    "power_draw_w": float(parts[5]) if parts[5] not in {"[N/A]", "N/A"} else None,
                    "temperature_c": int(float(parts[6])),
                }
            )
        except ValueError:
            continue
    return {"gpus": gpus} if gpus else None


def _npz_counts(root: Path) -> dict[str, Any]:
    if not root.is_dir():
        return {"count": 0, "bytes": 0}
    count = 0
    size = 0
    for path in root.rglob("*.npz"):
        try:
            count += 1
            size += path.stat().st_size
        except OSError:
            continue
    return {"count": count, "bytes": size}


def _feedback_summary(path: Path, limit: int = 2000) -> dict[str, Any]:
    if not path.is_file():
        return {"available": False, "path": str(path)}
    records: list[dict[str, Any]] = []
    try:
        with path.open("r", encoding="utf-8", errors="replace") as handle:
            lines = handle.readlines()[-limit:]
        for line in lines:
            try:
                item = json.loads(line)
            except json.JSONDecodeError:
                continue
            records.append(
                {
                    "ts": item.get("ts"),
                    "model": item.get("model"),
                    "mode": item.get("mode"),
                    "task": item.get("task"),
                    "prompt_tokens": item.get("prompt_tokens"),
                    "gen_tokens": item.get("gen_tokens"),
                    "motor_norm": item.get("motor_layer", {}).get("motor_norm"),
                    "chi_eff_mean": item.get("mps_layer", {}).get("chi_eff_mean"),
                    "bond_dim_max_mean": item.get("mps_layer", {}).get("bond_dim_max_mean"),
                    "step_traj": item.get("step_traj", {}).get("file") if isinstance(item.get("step_traj"), dict) else None,
                }
            )
    except OSError as exc:
        return {"available": False, "path": str(path), "error": str(exc)}
    if not records:
        return {"available": True, "path": str(path), "records": 0}
    prompt = [r["prompt_tokens"] for r in records if isinstance(r["prompt_tokens"], (int, float))]
    generation = [r["gen_tokens"] for r in records if isinstance(r["gen_tokens"], (int, float))]
    return {
        "available": True,
        "path": str(path),
        "records": len(records),
        "last": records[-1],
        "mean_prompt_tokens": round(sum(prompt) / len(prompt), 1) if prompt else None,
        "mean_gen_tokens": round(sum(generation) / len(generation), 1) if generation else None,
    }


def _trim_activation(activation: dict[str, Any]) -> dict[str, Any]:
    layers = activation.get("layers") or []
    norms = [layer.get("norm") for layer in layers if isinstance(layer, dict) and isinstance(layer.get("norm"), (int, float))]
    trimmed = {
        key: activation.get(key)
        for key in {"ts", "model", "mode", "task", "prompt_tokens", "gen_tokens", "step_traj"}
        if key in activation
    }
    trimmed["motor_layer"] = activation.get("motor_layer")
    trimmed["mps_layer"] = activation.get("mps_layer")
    trimmed["layers_summary"] = {
        "n": len(norms),
        "norm_min": round(min(norms), 4) if norms else None,
        "norm_max": round(max(norms), 4) if norms else None,
        "norm_mean": round(sum(norms) / len(norms), 4) if norms else None,
    }
    return trimmed


def _backup_latest(root: Path) -> dict[str, Any]:
    if not root.is_dir():
        return {"available": False, "path": str(root)}
    reports = sorted(root.glob("*.json"), key=lambda p: p.stat().st_mtime, reverse=True)
    if not reports:
        return {"available": False, "path": str(root)}
    path = reports[0]
    try:
        report = json.loads(path.read_text(encoding="utf-8"))
    except Exception as exc:  # noqa: BLE001
        return {"available": True, "path": str(path), "error": f"{type(exc).__name__}: {exc}"}
    return {
        "available": True,
        "path": str(path),
        "status": report.get("status"),
        "run_id": report.get("run_id"),
        "remote": report.get("remote"),
        "counts": report.get("counts"),
        "errors": report.get("errors"),
        "warnings": report.get("warnings"),
        "generated_at": report.get("generated_at") or report.get("timestamp"),
    }


def _disk() -> dict[str, Any]:
    result: dict[str, Any] = {}
    for label, path in {"root": "/", "tmp": "/tmp", "content": "/content"}.items():
        try:
            usage = shutil.disk_usage(path)
            result[label] = {"path": path, "total_bytes": usage.total, "free_bytes": usage.free}
        except OSError:
            continue
    return result


def _probe() -> dict[str, Any]:
    payload = {
        "model": "erika-27b",
        "messages": [{"role": "user", "content": "Responda apenas com a palavra OK."}],
        "max_tokens": 16,
        "temperature": 0,
        "chat_template_kwargs": {"enable_thinking": False},
    }
    started = time.perf_counter()
    try:
        request = urllib.request.Request(
            "http://127.0.0.1:8098/v1/chat/completions",
            data=json.dumps(payload).encode("utf-8"),
            headers={"Content-Type": "application/json"},
            method="POST",
        )
        with urllib.request.urlopen(request, timeout=30) as response:
            body = json.loads(response.read().decode("utf-8"))
        latency = round(time.perf_counter() - started, 3)
        usage = body.get("usage") or {}
        message = body.get("choices", [{}])[0].get("message", {})
        return {
            "ok": True,
            "latency_s": latency,
            "prompt_tokens": usage.get("prompt_tokens"),
            "completion_tokens": usage.get("completion_tokens"),
            "total_tokens": usage.get("total_tokens"),
            "finish_reason": body.get("choices", [{}])[0].get("finish_reason"),
            "content_chars": len(message.get("content") or ""),
        }
    except Exception as exc:  # noqa: BLE001
        return {"ok": False, "latency_s": round(time.perf_counter() - started, 3), "error": f"{type(exc).__name__}: {exc}"}


def collect(
    *,
    http: bool = True,
    probe: bool = False,
    activation_limit: int = 3,
    activation_log: Path = DEFAULT_ACTIVATION_LOG,
    npz_active: Path = DEFAULT_NPZ_ACTIVE,
    npz_archive: Path = DEFAULT_NPZ_ARCHIVE,
    npz_analysis: Path = DEFAULT_NPZ_ANALYSIS,
    backup_reports: Path = DEFAULT_BACKUP_REPORTS,
) -> dict[str, Any]:
    erika: dict[str, Any] = {"available": False}
    if http:
        try:
            erika["health"] = _http_json("http://127.0.0.1:8098/health")
            try:
                erika["models"] = _http_json("http://127.0.0.1:8098/v1/models")
            except Exception as exc:  # noqa: BLE001
                erika["models_error"] = f"{type(exc).__name__}: {exc}"
            try:
                activations = _http_json(
                    f"http://127.0.0.1:8098/erika/activations?limit={max(1, activation_limit)}"
                )
                erika["activations_last"] = [_trim_activation(item) for item in activations if isinstance(item, dict)]
            except Exception as exc:  # noqa: BLE001
                erika["activations_error"] = f"{type(exc).__name__}: {exc}"
        except Exception as exc:  # noqa: BLE001
            erika["health_error"] = f"{type(exc).__name__}: {exc}"

    analysis = None
    if npz_analysis.is_file():
        try:
            analysis = json.loads(npz_analysis.read_text(encoding="utf-8"))
        except Exception:  # noqa: BLE001
            analysis = {"error": "npz_archive_summary.json unreadable"}

    snapshot: dict[str, Any] = {
        "schema": "omnimind-ops-telemetry-v1",
        "generated_at": _utcnow(),
        "host": socket.gethostname(),
        "gpu": _gpu_snapshot(),
        "processes": _process_snapshot(
            ("llama-server", "erika", "uvicorn", "kilo", "opencode", "devin", "hermes", "omnimind")
        ),
        "erika": erika,
        "npz": {
            "active": _npz_counts(npz_active),
            "archive": _npz_counts(npz_archive),
        },
        "npz_analysis": analysis,
        "backup": _backup_latest(backup_reports),
        "disk": _disk(),
        "feedback": _feedback_summary(activation_log),
    }
    if probe:
        snapshot["probe"] = _probe()
    return snapshot


def _append(path: Path, snapshot: dict[str, Any]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
    if path.exists() and path.stat().st_size > 8 * 1024 * 1024:
        try:
            path.replace(path.with_suffix(path.suffix + ".1"))
        except OSError:
            pass
    with path.open("a", encoding="utf-8") as handle:
        handle.write(json.dumps(snapshot, ensure_ascii=False, sort_keys=True) + "\n")
    os.chmod(path, 0o600)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out-dir", type=Path, default=DEFAULT_OUT)
    parser.add_argument("--interval", type=int, default=30)
    parser.add_argument("--loop", action="store_true", help="repeat every --interval seconds")
    parser.add_argument("--probe", action="store_true", help="send a tiny 16-token probe")
    parser.add_argument("--activation-limit", type=int, default=3)
    parser.add_argument("--offline", action="store_true", help="skip HTTP requests")
    parser.add_argument("--npz-active", type=Path, default=DEFAULT_NPZ_ACTIVE)
    parser.add_argument("--npz-archive", type=Path, default=DEFAULT_NPZ_ARCHIVE)
    parser.add_argument("--npz-analysis", type=Path, default=DEFAULT_NPZ_ANALYSIS)
    parser.add_argument("--activation-log", type=Path, default=DEFAULT_ACTIVATION_LOG)
    parser.add_argument("--backup-reports", type=Path, default=DEFAULT_BACKUP_REPORTS)
    args = parser.parse_args(argv)

    out_dir = args.out_dir
    out_dir.mkdir(parents=True, exist_ok=True, mode=0o700)
    latest = out_dir / "ops_telemetry_latest.json"
    history = out_dir / "ops_telemetry.jsonl"
    samples = 0
    while True:
        started = time.monotonic()
        try:
            snapshot = collect(
                http=not args.offline,
                probe=args.probe,
                activation_limit=args.activation_limit,
                activation_log=args.activation_log,
                npz_active=args.npz_active,
                npz_archive=args.npz_archive,
                npz_analysis=args.npz_analysis,
                backup_reports=args.backup_reports,
            )
            snapshot["out_dir"] = str(out_dir)
            _append(history, snapshot)
            _atomic_json(latest, snapshot)
            samples += 1
            print(
                f"ops-telemetry {snapshot['generated_at']} "
                f"npz={snapshot['npz']['active']['count']}/{snapshot['npz']['archive']['count']} "
                f"backup={snapshot['backup'].get('status')} "
                f"feedback={snapshot['feedback'].get('records')}"
            )
        except Exception as exc:  # noqa: BLE001
            print(f"ops-telemetry error: {type(exc).__name__}: {exc}", file=sys.stderr)
        if not args.loop:
            break
        elapsed = time.monotonic() - started
        time.sleep(max(1, args.interval - elapsed))
    return 0


def _atomic_json(path: Path, payload: dict[str, Any]) -> None:
    tmp = path.with_suffix(path.suffix + ".tmp")
    tmp.write_text(json.dumps(payload, ensure_ascii=False, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    os.chmod(tmp, 0o600)
    os.replace(tmp, path)


if __name__ == "__main__":
    raise SystemExit(main())
