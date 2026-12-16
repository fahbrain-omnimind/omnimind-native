#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""OmniMind VM Daemon Watchdog: detects dead/stale daemons, logs incidents,
publishes bus alerts, restarts with bounded backoff, and optionally requests
local LLM triage for CLI dispatch."""
from __future__ import annotations

import argparse
import json
import os
import re
import signal
import sqlite3
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path
from typing import Any

REPO_ROOT = Path(__file__).resolve().parent.parent
DEFAULT_RUN_ROOT = Path(
    os.environ.get("OMNIMIND_RUN_ROOT", str(Path.home() / ".local" / "share" / "omnimind" / "run"))
)
DEFAULT_GEMELO_DB = REPO_ROOT / "data" / "monitor" / "sovereign_gemelo_runtime.sqlite"
DEFAULT_TARGET_BIN = REPO_ROOT / "target" / "release"

DAEMON_SPECS: dict[str, tuple[str, list[str]]] = {
    "integration-loop": ("omnimind-integration-loop-service", ["--ticks", "0", "--interval-ms", "500"]),
    "workspace": ("omnimind-workspace-service", ["--ticks", "0", "--interval-ms", "1000"]),
    "shm": ("omnimind-shm-service", ["--ticks", "0", "--interval-ms", "1000"]),
    "kernel-core": ("omnimind-kernel-core-service", ["--ticks", "0", "--interval-ms", "1000"]),
    "mesh": ("omnimind-mesh-service", ["--ticks", "0", "--interval-ms", "1000"]),
    "admissibility": ("omnimind-admissibility-service", ["--ticks", "0", "--interval-ms", "2000"]),
    "affect": ("omnimind-affect-service", ["--ticks", "0", "--interval-ms", "1000"]),
    "bayesian": ("omnimind-bayesian-service", ["--ticks", "0", "--interval-ms", "1000"]),
    "consciousness": ("omnimind-consciousness-service", ["--ticks", "0", "--interval-ms", "1000"]),
    "iit": ("omnimind-iit-service", ["--ticks", "0", "--interval-ms", "2000"]),
    "septenary": ("omnimind-septenary-service", ["--ticks", "0", "--interval-ms", "1000"]),
    "shadow": ("omnimind-shadow-service", ["--ticks", "0", "--interval-ms", "1000", "--mode", "full-twin"]),
    "ternary": ("omnimind-ternary-service", ["--ticks", "0", "--interval-ms", "1000"]),
    "vector": ("omnimind-vector-service", ["--ticks", "0", "--interval-ms", "1000"]),
}


def _redact(text: str) -> str:
    text = re.sub(r"(ghp_|hf_|sk-|AIza)[A-Za-z0-9_\-]{12,}", "[REDACTED_TOKEN]", text)
    text = text.replace(str(Path.home()), "$HOME")
    return text


def _pid_alive(pid: int) -> bool:
    if pid <= 1:
        return False
    return Path(f"/proc/{pid}").is_dir()


def _tail_log(log_path: Path, lines: int = 25) -> str:
    if not log_path.is_file():
        return ""
    try:
        raw = log_path.read_text(encoding="utf-8", errors="replace").splitlines()
        return _redact("\n".join(raw[-lines:]))
    except OSError:
        return ""


def _publish_bus_incident(run_root: Path, incident: dict[str, Any]) -> None:
    bus_db = run_root / "bus" / "bus.sqlite"
    if not bus_db.is_file():
        return
    try:
        conn = sqlite3.connect(str(bus_db), timeout=2.0)
        try:
            conn.execute(
                "INSERT INTO bus_events (ts, topic, origin, kind, payload_json) VALUES (?, ?, ?, ?, ?)",
                (
                    time.time(),
                    "watchdog.incident",
                    "omnimind_watchdog",
                    "incident",
                    json.dumps(incident, ensure_ascii=False),
                ),
            )
            conn.commit()
        finally:
            conn.close()
    except Exception:
        pass


def _validate_loopback_url(url: str) -> str:
    parsed = urllib.parse.urlparse(url.strip())
    if parsed.scheme not in {"http", "https"} or parsed.hostname not in {"127.0.0.1", "localhost", "::1"}:
        raise ValueError(f"non-loopback URL rejected: {url!r}")
    return url.rstrip("/")


def _triage_with_erika(erika_url: str, incident: dict[str, Any]) -> str | None:
    base = _validate_loopback_url(erika_url)
    prompt = (
        f"Daemon '{incident['daemon']}' falhou na VM ({incident['reason']}). "
        f"Log resumido:\n{incident.get('log_tail', '')[:1200]}\n\n"
        "Em 3 linhas objetivas: causa provável, risco e qual CLI/ação despachar se persistir."
    )
    body = json.dumps(
        {
            "model": "erika-qwen35-27b-live",
            "messages": [{"role": "user", "content": prompt}],
            "max_tokens": 220,
            "temperature": 0.1,
        }
    ).encode("utf-8")
    req = urllib.request.Request(
        f"{base}/v1/chat/completions",
        data=body,
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=20) as resp:
            data = json.loads(resp.read().decode("utf-8"))
        return str(data["choices"][0]["message"]["content"]).strip()
    except (urllib.error.URLError, OSError, KeyError, ValueError):
        return None


def _pid_is_service(pid: int | None, bin_name: str) -> bool:
    """True se `pid` está vivo e o cmdline contém `bin_name` (evita matar PID reciclado)."""
    if pid is None or pid <= 0 or not _pid_alive(pid):
        return False
    try:
        raw = Path(f"/proc/{pid}/cmdline").read_bytes()
    except OSError:
        return False
    return bin_name.encode() in raw


def _terminate_previous(pid: int | None, bin_name: str, grace_s: float = 10.0) -> str:
    """Encerra a instância anterior (SIGTERM, depois SIGKILL) antes de religar.

    Sem isto, um daemon vivo porém com métricas atrasadas/degradadas ganha uma
    segunda cópia que disputa o mesmo `state.sqlite`, o que atrasa ambas e
    dispara novos restarts em cascata.
    """
    if not _pid_is_service(pid, bin_name):
        return "none"
    assert pid is not None
    try:
        os.kill(pid, signal.SIGTERM)
    except OSError:
        return "none"
    deadline = time.time() + grace_s
    while time.time() < deadline:
        if not _pid_is_service(pid, bin_name):
            return "terminated"
        time.sleep(0.2)
    try:
        os.kill(pid, signal.SIGKILL)
    except OSError:
        pass
    return "killed"


def _restart_daemon(run_root: Path, bin_dir: Path, name: str) -> tuple[bool, int | None, str]:
    bin_name, extra_args = DAEMON_SPECS[name]
    bin_path = bin_dir / bin_name
    if not bin_path.is_file():
        return False, None, f"binary missing: {bin_path}"
    state_dir = run_root / name
    state_dir.mkdir(parents=True, exist_ok=True)
    old_pid: int | None = None
    pid_file = state_dir / "service.pid"
    if pid_file.is_file():
        try:
            old_pid = int(pid_file.read_text(encoding="utf-8").strip())
        except ValueError:
            old_pid = None
    prev = _terminate_previous(old_pid, bin_name)
    cmd = [str(bin_path), *extra_args, "--state-dir", str(state_dir)]
    if name == "shadow":
        cmd.extend(["--project-root", str(run_root / "gemelo")])
    env = os.environ.copy()
    env.setdefault("OMNIMIND_RUN_ROOT", str(run_root))
    if name == "kernel-core" and DEFAULT_GEMELO_DB.is_file():
        env.setdefault("OMNI_GEMELO_DB", str(DEFAULT_GEMELO_DB))
    log_path = state_dir / "service.log"
    with log_path.open("ab") as log_f:
        proc = subprocess.Popen(
            cmd,
            stdout=log_f,
            stderr=subprocess.STDOUT,
            stdin=subprocess.DEVNULL,
            env=env,
            start_new_session=True,
        )
    (state_dir / "service.pid").write_text(f"{proc.pid}\n", encoding="utf-8")
    return True, proc.pid, f"restarted(prev={prev})"


def _renice_pid(pid: int, nice_val: int) -> bool:
    try:
        os.setpriority(os.PRIO_PROCESS, pid, nice_val)
        return True
    except OSError:
        return False


def _check_http_health(url: str, timeout: float = 3.0) -> tuple[bool, str]:
    try:
        parsed = urllib.parse.urlparse(url.strip())
        if parsed.scheme not in {"http", "https"} or parsed.hostname not in {"127.0.0.1", "localhost", "::1"}:
            return False, "rejected_non_loopback_url"
        with urllib.request.urlopen(url, timeout=timeout) as resp:
            return (200 <= resp.status < 300), f"http_{resp.status}"
    except Exception as exc:
        return False, f"{type(exc).__name__}: {exc}"


def check_once(
    run_root: Path,
    bin_dir: Path,
    *,
    stale_s: float = 120.0,
    cooldown_s: float = 60.0,
    degraded_restart_streak: int = 3,
    mesh_nice: int = -5,
    last_restart: dict[str, float] | None = None,
    degraded_streaks: dict[str, int] | None = None,
    triage_llm: bool = False,
    erika_url: str = "http://127.0.0.1:8081",
) -> dict[str, Any]:
    now = time.time()
    incidents: list[dict[str, Any]] = []
    healthy: list[str] = []
    restarts = last_restart if last_restart is not None else {}
    streaks = degraded_streaks if degraded_streaks is not None else {}
    renice_applied = 0

    for name in sorted(DAEMON_SPECS):
        sdir = run_root / name
        pid_file = sdir / "service.pid"
        metrics_file = sdir / "metrics.json"
        pid: int | None = None
        if pid_file.is_file():
            try:
                pid = int(pid_file.read_text(encoding="utf-8").strip())
            except ValueError:
                pid = None
        alive = _pid_alive(pid) if pid is not None else False
        stale_reason: str | None = None
        if not alive:
            stale_reason = f"process_dead(pid={pid})"
            streaks[name] = 0
        elif metrics_file.is_file():
            try:
                m = json.loads(metrics_file.read_text(encoding="utf-8"))
                updated = float(m.get("updated_at") or 0.0)
                st = str(m.get("status") or "")
                if updated > 0 and (now - updated) > stale_s:
                    stale_reason = f"metrics_stale({now - updated:.1f}s > {stale_s}s)"
                elif st == "failed":
                    stale_reason = "status=failed"
                elif st == "degraded":
                    streaks[name] = streaks.get(name, 0) + 1
                    if streaks[name] >= degraded_restart_streak:
                        reasons = (m.get("domain") or {}).get("degraded_reasons") or m.get("reason")
                        stale_reason = f"degraded_persistent(streak={streaks[name]}, reasons={reasons})"
                else:
                    streaks[name] = 0
            except (OSError, ValueError, TypeError):
                stale_reason = "metrics_unreadable"

        if stale_reason is None:
            healthy.append(name)
            if pid is not None and name in {"integration-loop", "workspace", "kernel-core", "mesh"}:
                if _renice_pid(pid, mesh_nice):
                    renice_applied += 1
            continue

        incident: dict[str, Any] = {
            "ts": now,
            "iso": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(now)),
            "daemon": name,
            "pid": pid,
            "reason": stale_reason,
            "log_tail": _tail_log(sdir / "service.log", 25),
            "action": "skipped_cooldown",
        }
        if (now - restarts.get(name, 0.0)) >= cooldown_s:
            ok, new_pid, msg = _restart_daemon(run_root, bin_dir, name)
            restarts[name] = now
            streaks[name] = 0
            incident["action"] = msg
            incident["restarted"] = ok
            incident["new_pid"] = new_pid
            if ok and new_pid is not None and name in {"integration-loop", "workspace", "kernel-core", "mesh"}:
                if _renice_pid(new_pid, mesh_nice):
                    incident["reniced"] = mesh_nice
        if triage_llm:
            triage = _triage_with_erika(erika_url, incident)
            if triage:
                incident["erika_triage"] = triage
                dispatch_path = run_root / "watchdog_cli_dispatch.json"
                dispatch_path.write_text(
                    json.dumps(incident, ensure_ascii=False, indent=2) + "\n",
                    encoding="utf-8",
                )
        incidents.append(incident)
        with (run_root / "watchdog_incidents.jsonl").open("a", encoding="utf-8") as fh:
            fh.write(json.dumps(incident, ensure_ascii=False) + "\n")
        _publish_bus_incident(run_root, incident)

    # Check erika_server HTTP health and backup_alert.json as part of whole-system watch
    erika_ok, erika_detail = _check_http_health(f"{erika_url.rstrip('/')}/health")
    if not erika_ok:
        inc = {
            "ts": now,
            "iso": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(now)),
            "daemon": "erika_server",
            "reason": f"health_failed({erika_detail})",
            "action": "alert_only",
        }
        incidents.append(inc)
        _publish_bus_incident(run_root, inc)

    backup_alert = run_root / "backup_alert.json"
    if backup_alert.is_file():
        try:
            ba = json.loads(backup_alert.read_text(encoding="utf-8"))
            if ba.get("ok") is False:
                inc = {
                    "ts": now,
                    "iso": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(now)),
                    "daemon": "backup_supervisor",
                    "reason": f"backup_failed({ba.get('detail', '')[:200]})",
                    "action": "alert_only",
                }
                incidents.append(inc)
                _publish_bus_incident(run_root, inc)
        except (OSError, ValueError):
            pass

    return {
        "ok": len(incidents) == 0,
        "ts": now,
        "healthy_count": len(healthy),
        "renice_applied": renice_applied,
        "erika_ok": erika_ok,
        "incidents": incidents,
    }


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description="OmniMind VM Daemon Watchdog")
    ap.add_argument("--run-root", type=Path, default=DEFAULT_RUN_ROOT)
    ap.add_argument("--bin-dir", type=Path, default=DEFAULT_TARGET_BIN)
    ap.add_argument("--interval", type=float, default=30.0)
    ap.add_argument("--stale-s", type=float, default=120.0)
    ap.add_argument("--cooldown-s", type=float, default=60.0)
    ap.add_argument("--degraded-streak", type=int, default=3)
    ap.add_argument("--mesh-nice", type=int, default=-5)
    ap.add_argument("--triage-llm", action="store_true")
    ap.add_argument("--erika-url", default="http://127.0.0.1:8081")
    ap.add_argument("--once", action="store_true")
    args = ap.parse_args(argv)

    last_restart: dict[str, float] = {}
    degraded_streaks: dict[str, int] = {}
    while True:
        res = check_once(
            args.run_root,
            args.bin_dir,
            stale_s=args.stale_s,
            cooldown_s=args.cooldown_s,
            degraded_restart_streak=args.degraded_streak,
            mesh_nice=args.mesh_nice,
            last_restart=last_restart,
            degraded_streaks=degraded_streaks,
            triage_llm=args.triage_llm,
            erika_url=args.erika_url,
        )
        print(json.dumps(res, ensure_ascii=False), flush=True)
        if args.once:
            return 0 if res["ok"] else 1
        time.sleep(max(5.0, args.interval))


if __name__ == "__main__":
    raise SystemExit(main())
