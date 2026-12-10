#!/usr/bin/env python3
"""Supervisor dual-mode para a base OmniMind (daemon + servidor Erika).

Modos:
- systemd: i5 bare metal (Linux, sem VM). O systemd gerencia os serviços e
  reinicia; este script instala unidades/env e faz auditoria/status/restart
  por pedido (ou atua como orquestrador de continuidade).
- loop: VM/QEMU/Colab (container ou VM, sem systemd confiável). Este script
  gerencia os processos filhos, healthchecks, restart com backoff, circuit
  breaker e auditoria de bancos/shim.

Kernel ternário (sempre dual):
- proc: /proc/omnimind/ternary + ternary_state (i5 com módulo ou guest QEMU
  com o módulo carregado);
- simulated: arquivos sob runtime_config (Colab/VM sem módulo);
- auto: usa proc se existir; senão simulated com WARN (correção);
- off: desliga a ponte.

Nunca assume que "sem VM = sem kernel" nem que "VM = sem kernel": a detecção
é por filesystem/proc e pode ser sobrescrita (`--mode`, `--kernel-mode`).
"""

from __future__ import annotations

import argparse
import json
import logging
import os
import shutil
import signal
import sqlite3
import stat
import subprocess
import sys
import tempfile
import time
import urllib.request
from dataclasses import dataclass
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
LOG = logging.getLogger("supervisor-erika")


class KernelModeError(RuntimeError):
    pass


@dataclass
class Profile:
    mode: str  # baremetal | vm | container | unknown
    systemd: bool
    container: bool
    vm: bool
    virt: str | None
    kernel_proc: bool
    suggested_runner: str  # systemd | loop

    def as_dict(self) -> dict[str, Any]:
        return {
            "mode": self.mode,
            "systemd": self.systemd,
            "container": self.container,
            "vm": self.vm,
            "virt": self.virt,
            "kernel_proc": self.kernel_proc,
            "suggested_runner": self.suggested_runner,
        }


def _cgroup_is_container() -> bool:
    try:
        cg = Path("/proc/1/cgroup").read_text()
    except OSError:
        return False
    return any(marker in cg for marker in ("docker", "kubepods", "containerd", "lxc"))


def detect_env() -> Profile:
    forced = os.getenv("OMNI_ENV_MODE", "").strip().lower()
    container = forced == "container" or Path("/.dockerenv").exists() or _cgroup_is_container()
    vm = forced == "vm" or Path("/sys/hypervisor/type").exists()
    systemd_env = os.getenv("OMNI_SYSTEMD", "").strip()
    if systemd_env == "1":
        systemd = True
    elif systemd_env == "0":
        systemd = False
    else:
        systemd = Path("/run/systemd/system").exists() and not container and not vm

    if forced in ("baremetal", "vm", "container"):
        mode = forced
    elif container:
        mode = "container"
    elif vm:
        mode = "vm"
    else:
        mode = "baremetal"

    kernel_proc = Path("/proc/omnimind/ternary").exists() and Path(
        "/proc/omnimind/ternary_state"
    ).exists()
    suggested = "systemd" if (mode == "baremetal" and systemd) else "loop"
    return Profile(
        mode=mode,
        systemd=systemd,
        container=container,
        vm=vm,
        virt=os.getenv("OMNI_VIRT_PLATFORM") or ("kvm" if vm else None),
        kernel_proc=kernel_proc,
        suggested_runner=suggested,
    )


@dataclass
class KernelPlan:
    kind: str  # proc | simulated | off
    daemon_flag: str  # native | local | off
    write: Path
    read: Path
    note: str


def resolve_kernel_mode(
    mode: str,
    root: Path,
    proc_available: bool,
    allow_missing: bool = False,
    proc_write: Path | None = None,
    proc_read: Path | None = None,
    sim_write: Path | None = None,
    sim_read: Path | None = None,
) -> KernelPlan:
    proc_write = proc_write or Path("/proc/omnimind/ternary")
    proc_read = proc_read or Path("/proc/omnimind/ternary_state")
    sim_write = sim_write or root / "runtime_config/kernel_ternary/ternary"
    sim_read = sim_read or root / "runtime_config/kernel_ternary/ternary_state"

    if mode == "off":
        return KernelPlan("off", "off", proc_write, proc_read, "ponte desligada")
    if mode == "proc":
        if proc_available:
            return KernelPlan("proc", "native", proc_write, proc_read, "proc do kernel")
        if allow_missing:
            LOG.warning("kernel proc indisponivel; usando simulated (--allow-missing-kernel)")
            return KernelPlan("simulated", "local", sim_write, sim_read, "fallback simulado")
        raise KernelModeError(
            f"kernel proc indisponivel em {proc_write}/{proc_read}; use --kernel-mode simulated|auto ou --allow-missing-kernel"
        )
    if mode == "simulated":
        sim_write.parent.mkdir(parents=True, exist_ok=True)
        return KernelPlan("simulated", "local", sim_write, sim_read, "arquivos simulados (readback echo)")
    # auto
    if proc_available:
        return KernelPlan("proc", "native", proc_write, proc_read, "proc detectado")
    LOG.warning("kernel proc indisponivel; usando simulated (auto)")
    return KernelPlan("simulated", "local", sim_write, sim_read, "fallback simulado (echo)")


def backoff_delay(failures: int, base: float = 5.0, factor: float = 2.0, cap: float = 60.0) -> float:
    if failures <= 0:
        return 0.0
    return min(cap, base * (factor ** (failures - 1)))


class Circuit:
    def __init__(self, max_consecutive: int = 5, open_s: float = 60.0) -> None:
        self.max_consecutive = max_consecutive
        self.open_s = open_s
        self.consecutive = 0
        self.opened_at: float | None = None

    def record_failure(self) -> None:
        self.consecutive += 1
        if self.consecutive >= self.max_consecutive and self.opened_at is None:
            self.opened_at = time.time()
            LOG.error("circuit breaker aberto por %ss após %s falhas", self.open_s, self.consecutive)

    def record_success(self) -> None:
        self.consecutive = 0
        self.opened_at = None

    def allow(self) -> bool:
        if self.opened_at is None:
            return True
        if time.time() - self.opened_at >= self.open_s:
            LOG.warning("circuit breaker rearmado")
            self.opened_at = None
            self.consecutive = 0
            return True
        return False


def http_health(port: int, host: str = "127.0.0.1", timeout: float = 2.0) -> tuple[bool, str]:
    if host not in {"127.0.0.1", "localhost", "::1"}:
        return False, "health host must be loopback for plain HTTP"
    host_part = f"[{host}]" if host == "::1" else host
    # Loopback-only health probe: plain HTTP is intentional (no TLS, no
    # credentials; remote hosts are rejected above). Sonar S5332 accepted.
    url = f"http://{host_part}:{port}/health"  # NOSONAR
    try:
        with urllib.request.urlopen(url, timeout=timeout) as resp:  # NOSONAR
            payload = json.loads(resp.read())
        return resp.status == 200 and payload.get("status") == "ok", f"status={payload.get('status')}"
    except Exception as exc:  # noqa: BLE001
        return False, str(exc)


def db_freshness(db: Path, stale_s: float, grace_s: float, started_at: float) -> tuple[bool, str]:
    if not db.exists():
        return False, f"db ausente: {db}"
    try:
        # as_uri() percent-encodes URI syntax in the path.
        conn = sqlite3.connect(db.resolve().as_uri() + "?mode=ro", uri=True, timeout=5)
        try:
            row = conn.execute("SELECT MAX(ts_utc) FROM shadow_telemetry").fetchone()
        finally:
            conn.close()
    except sqlite3.Error as exc:
        return False, str(exc)
    if row is None or row[0] is None:
        if time.time() - started_at < grace_s:
            return True, "sem linhas ainda (grace)"
        return False, "sem telemetria"
    age = time.time() - float(row[0])
    return age <= stale_s, f"idade={age:.1f}s"


def run_audit(
    root: Path,
    gemelo_db: Path,
    machine_db: Path,
    proc_read: Path,
    daemon_bin: Path,
    ko: Path,
    timeout: float = 30.0,
) -> dict[str, Any]:
    script = root / "scripts/audit_kernel_system.py"
    if not script.exists():
        return {"ok": None, "error": f"audit script not found: {script}"}
    fd, out_name = tempfile.mkstemp(prefix="audit_", suffix=".json")
    os.close(fd)
    out = Path(out_name)
    cmd = [
        sys.executable,
        str(script),
        "--gemelo-db",
        str(gemelo_db),
        "--machine-db",
        str(machine_db),
        "--proc-read",
        str(proc_read),
        "--daemon-bin",
        str(daemon_bin),
        "--ko",
        str(ko),
        "--json",
        str(out),
    ]
    try:
        proc = subprocess.run(
            cmd, capture_output=True, text=True, timeout=timeout, check=False
        )
    except subprocess.TimeoutExpired:
        out.unlink(missing_ok=True)
        return {"ok": False, "error": f"audit timeout after {timeout}s"}
    report: dict[str, Any] = {"ok": proc.returncode == 0, "returncode": proc.returncode}
    if out.exists():
        try:
            report.update(json.loads(out.read_text()))
        except json.JSONDecodeError:
            pass
        out.unlink(missing_ok=True)
    if proc.stderr.strip():
        report["stderr"] = proc.stderr[-1000:]
    return report


def build_daemon_cmd(
    daemon_bin: Path,
    root: Path,
    plan: KernelPlan,
    shm: Path,
    gemelo_db: Path,
) -> list[str]:
    cmd = [
        str(daemon_bin),
        "--mode",
        "observer",
        "--project-root",
        str(root),
        "--kernel-ternary",
        plan.daemon_flag,
        "--kernel-ternary-write",
        str(plan.write),
        "--kernel-ternary-read",
        str(plan.read),
        "--shm-path",
        str(shm),
        "--db-path",
        str(gemelo_db),
    ]
    if plan.kind == "simulated":
        cmd += ["--kernel-ternary-env", "simulated"]
    return cmd


def build_server_env(
    root: Path,
    plan: KernelPlan,
    gemelo_db: Path,
    machine_db: Path,
    shm: Path,
    act_dir: Path,
    host: str,
    port: int,
    upstream: str,
) -> dict[str, str]:
    env = os.environ.copy()
    env.update(
        {
            "OMNI_PROJECT_ROOT": str(root),
            "OMNI_GEMELO_DB": str(gemelo_db),
            "OMNI_MACHINE_TERNARY_DB": str(machine_db),
            "OMNI_KERNEL_TERNARY_WRITE": str(plan.write),
            "OMNI_KERNEL_TERNARY_READ": str(plan.read),
            "OMNI_GEMELO_SHM": str(shm),
            "OMNI_ACT_VEC_DIR": str(act_dir),
            "OMNI_ERIKA_HOST": host,
            "OMNI_ERIKA_PORT": str(port),
        }
    )
    if upstream:
        env["ERIKA_UPSTREAM_URL"] = upstream
    if plan.kind == "simulated":
        env["OMNIMIND_KERNEL_TERNARY_ECHO"] = "1"
        env["OMNIMIND_KERNEL_TERNARY_ENV"] = "simulated"
    return env


class Supervisor:
    def __init__(
        self,
        root: Path,
        mode: str,
        services: str,
        daemon_bin: Path,
        interval: float,
        daemon_stale_s: float,
        grace_s: float,
        server_timeout: float,
        host: str,
        port: int,
        upstream: str,
        gemelo_db: Path,
        machine_db: Path,
        shm: Path,
        act_dir: Path,
        kernel_mode: str,
        allow_missing_kernel: bool,
        kernel_write: Path | None,
        kernel_read: Path | None,
        base_delay: float,
        max_delay: float,
        max_consecutive: int,
        open_s: float,
        audit: bool,
        no_audit: bool,
        start_timeout: float,
    ) -> None:
        self.root = root
        self.forced_mode = mode
        self.services = services
        self.daemon_bin = daemon_bin
        self.interval = interval
        self.daemon_stale_s = daemon_stale_s
        self.grace_s = grace_s
        self.server_timeout = server_timeout
        self.host = host
        self.port = port
        self.upstream = upstream
        self.gemelo_db = gemelo_db
        self.machine_db = machine_db
        self.shm = shm
        self.act_dir = act_dir
        self.kernel_mode = kernel_mode
        self.allow_missing_kernel = allow_missing_kernel
        self.kernel_write = kernel_write
        self.kernel_read = kernel_read
        self.base_delay = base_delay
        self.max_delay = max_delay
        self.circuit = Circuit(max_consecutive, open_s)
        self.audit_enabled = audit and not no_audit
        self.start_timeout = start_timeout

        self.profile = detect_env()
        self.plan = resolve_kernel_mode(
            kernel_mode,
            root,
            self.profile.kernel_proc,
            allow_missing_kernel,
            proc_write=kernel_write,
            proc_read=kernel_read,
            sim_write=kernel_write,
            sim_read=kernel_read,
        )
        self.daemon_proc: subprocess.Popen | None = None
        self.server_proc: subprocess.Popen | None = None
        self.daemon_started_at = 0.0
        self.pids_dir = root / "runtime_config/pids"
        self.logs_dir = root / "logs"
        self.pids_dir.mkdir(parents=True, exist_ok=True)
        self.logs_dir.mkdir(parents=True, exist_ok=True)
        self.last_audit: dict[str, Any] = {}
        self.stop_requested = False

    # --- process helpers ---------------------------------------------------
    def _pid_file(self, name: str) -> Path:
        return self.pids_dir / f"{name}.pid"

    def _write_pid(self, name: str, proc: subprocess.Popen) -> None:
        self._pid_file(name).write_text(str(proc.pid))

    def _clear_pid(self, name: str) -> None:
        try:
            self._pid_file(name).unlink()
        except OSError:
            pass

    def _popen(self, cmd: list[str], env: dict[str, str], log: Path) -> subprocess.Popen:
        log.parent.mkdir(parents=True, exist_ok=True)
        fh = log.open("ab", buffering=0)
        return subprocess.Popen(
            cmd,
            env=env,
            stdout=fh,
            stderr=subprocess.STDOUT,
            start_new_session=True,
            cwd=str(self.root),
        )

    def start_daemon(self) -> None:
        if self.daemon_proc and self.daemon_proc.poll() is None:
            return
        cmd = build_daemon_cmd(
            self.daemon_bin, self.root, self.plan, self.shm, self.gemelo_db
        )
        LOG.info("starting daemon: %s", " ".join(cmd))
        env = os.environ.copy()
        if self.plan.kind == "simulated":
            env["OMNIMIND_KERNEL_TERNARY_ECHO"] = "1"
            env["OMNIMIND_KERNEL_TERNARY_ENV"] = "simulated"
        self.daemon_proc = self._popen(cmd, env, self.logs_dir / "gemelo-daemon.log")
        self._write_pid("gemelo-daemon", self.daemon_proc)
        self.daemon_started_at = time.time()

    def start_server(self) -> None:
        if self.server_proc and self.server_proc.poll() is None:
            return
        env = build_server_env(
            self.root,
            self.plan,
            self.gemelo_db,
            self.machine_db,
            self.shm,
            self.act_dir,
            self.host,
            self.port,
            self.upstream,
        )
        cmd = [
            sys.executable,
            "-m",
            "uvicorn",
            "server.erika_server:app",
            "--host",
            self.host,
            "--port",
            str(self.port),
            "--app-dir",
            str(self.root),
        ]
        LOG.info("starting server: %s", " ".join(cmd))
        self.server_proc = self._popen(cmd, env, self.logs_dir / "erika-server.log")
        self._write_pid("erika-server", self.server_proc)

    def stop_daemon(self) -> None:
        self._stop_child("gemelo-daemon", self.daemon_proc)
        self.daemon_proc = None

    def stop_server(self) -> None:
        self._stop_child("erika-server", self.server_proc)
        self.server_proc = None

    def _stop_child(self, name: str, proc: subprocess.Popen | None) -> None:
        if proc is None:
            self._clear_pid(name)
            return
        if proc.poll() is None:
            LOG.info("stopping %s (pid %s)", name, proc.pid)
            proc.terminate()
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait(timeout=5)
        self._clear_pid(name)

    # --- health -------------------------------------------------------------
    def daemon_health(self) -> tuple[bool, str]:
        if self.daemon_proc is None or self.daemon_proc.poll() is not None:
            return False, "daemon not running"
        return db_freshness(
            self.gemelo_db, self.daemon_stale_s, self.grace_s, self.daemon_started_at
        )

    def server_health(self) -> tuple[bool, str]:
        if self.server_proc is None or self.server_proc.poll() is not None:
            return False, "server not running"
        return http_health(self.port, self.host, self.server_timeout)

    def _daemon_health_any(self) -> tuple[bool, str]:
        if self.daemon_proc is not None and self.daemon_proc.poll() is None:
            return self.daemon_health()
        if self._pid_alive("gemelo-daemon"):
            return db_freshness(self.gemelo_db, self.daemon_stale_s, 0, 0)
        return False, "not running"

    def _server_health_any(self) -> tuple[bool, str]:
        if self.server_proc is not None and self.server_proc.poll() is None:
            return self.server_health()
        if self._pid_alive("erika-server"):
            return http_health(self.port, self.host, self.server_timeout)
        return False, "not running"

    def services_health(self) -> tuple[bool, list[str]]:
        problems: list[str] = []
        if self.services in ("daemon", "both"):
            ok, detail = self._daemon_health_any()
            if not ok:
                problems.append(f"daemon: {detail}")
        if self.services in ("server", "both"):
            ok, detail = self._server_health_any()
            if not ok:
                problems.append(f"server: {detail}")
        return (not problems), problems

    # --- audit --------------------------------------------------------------
    def do_audit(self) -> dict[str, Any]:
        if not self.audit_enabled:
            return {"ok": None, "skipped": True}
        proc_read = self.plan.read if self.plan.kind != "off" else Path("/nonexistent/ternary_state")
        report = run_audit(
            self.root,
            self.gemelo_db,
            self.machine_db,
            proc_read,
            self.daemon_bin,
            self.root / "kernel_module/omnimind_ternary.ko",
        )
        self.last_audit = report
        if report.get("ok") is False:
            LOG.error("audit FAIL: %s", report.get("error") or "failures detected")
        elif report.get("ok") is True:
            LOG.info("audit OK")
        return report

    # --- cycle --------------------------------------------------------------
    def _wait_health(self, timeout: float) -> bool:
        deadline = time.time() + timeout
        while time.time() < deadline:
            ok, _ = self.services_health()
            if ok:
                return True
            time.sleep(0.5)
        return False

    def cycle(self, start: bool = True) -> dict[str, Any]:
        if not self.circuit.allow():
            return {"ok": False, "circuit_open": True, "problems": ["circuit open"]}

        restarted: list[str] = []
        if start:
            if self.services in ("daemon", "both") and (
                self.daemon_proc is None or self.daemon_proc.poll() is not None
            ):
                self.start_daemon()
                restarted.append("daemon")
            if self.services in ("server", "both") and (
                self.server_proc is None or self.server_proc.poll() is not None
            ):
                self.start_server()
                restarted.append("server")
            if restarted and not self._wait_health(self.start_timeout):
                pass  # health check abaixo registra o problema

        ok, problems = self.services_health()
        audit = self.do_audit()
        audit_failed = audit.get("ok") is False

        if ok and not audit_failed:
            self.circuit.record_success()
            return {
                "ok": True,
                "health_ok": True,
                "audit_ok": not audit_failed,
                "circuit_open": False,
                "problems": [],
                "restarted": restarted,
                "audit": audit.get("ok"),
            }

        if not ok:
            self.circuit.record_failure()
        return {
            "ok": False,
            "health_ok": ok,
            "audit_ok": not audit_failed,
            "circuit_open": self.circuit.opened_at is not None,
            "problems": problems + (["audit"] if audit_failed else []),
            "restarted": restarted,
            "audit": audit.get("ok"),
        }

    def services_to_restart(self) -> list[str]:
        restart: list[str] = []
        if self.services in ("daemon", "both"):
            ok, _ = self._daemon_health_any()
            if not ok:
                restart.append("daemon")
        if self.services in ("server", "both"):
            ok, _ = self._server_health_any()
            if not ok:
                restart.append("server")
        return restart

    def run_forever(self) -> int:
        LOG.info(
            "supervisor iniciado: env=%s runner=%s kernel=%s (%s) services=%s interval=%ss",
            self.profile.mode,
            self.forced_mode,
            self.plan.kind,
            self.plan.note,
            self.services,
            self.interval,
        )
        failures = 0
        while not self.stop_requested:
            result = self.cycle(start=True)
            health_ok = result.get("health_ok", result.get("ok"))
            audit_ok = result.get("audit_ok", result.get("ok"))
            if health_ok and audit_ok is not False:
                failures = 0
            elif not health_ok:
                failures += 1
                delay = backoff_delay(failures, self.base_delay, 2.0, self.max_delay)
                LOG.warning("falha de servico (%s); restart em %.0fs", result.get("problems"), delay)
                if self.circuit.allow() and not result.get("circuit_open"):
                    for name in self.services_to_restart():
                        if name == "daemon":
                            self.stop_daemon()
                            self.start_daemon()
                        else:
                            self.stop_server()
                            self.start_server()
                    time.sleep(min(delay, self.interval))
                else:
                    time.sleep(self.interval)
            else:
                # audit failure only: do not kill healthy services
                failures = 0
                LOG.error("audit falhou; servicos seguem rodando: %s", result.get("problems"))
            time.sleep(self.interval)
        self.shutdown()
        return 0

    def shutdown(self) -> None:
        LOG.info("shutdown: encerrando filhos")
        self.stop_server()
        self.stop_daemon()

    def install_signal_handlers(self) -> None:
        def handler(_signum, _frame):
            self.stop_requested = True

        signal.signal(signal.SIGTERM, handler)
        signal.signal(signal.SIGINT, handler)

    # --- status/once/systemd -------------------------------------------------
    def _pid_alive(self, name: str) -> bool:
        try:
            pid = int(self._pid_file(name).read_text().strip())
            os.kill(pid, 0)
            return True
        except (OSError, ValueError):
            return False

    def status(self) -> dict[str, Any]:
        systemd_mode = self.forced_mode == "systemd"
        units: dict[str, bool] = {}
        if systemd_mode:
            units = {u: self._systemd_active(u) for u in self.systemd_units()}
            daemon_running = units.get("omnimind-gemelo-daemon.service", False)
            server_running = units.get("omnimind-erika-server.service", False)
        else:
            daemon_running = (self.daemon_proc is not None and self.daemon_proc.poll() is None) or self._pid_alive("gemelo-daemon")
            server_running = (self.server_proc is not None and self.server_proc.poll() is None) or self._pid_alive("erika-server")

        if daemon_running:
            if systemd_mode or self.daemon_proc is None or self.daemon_proc.poll() is not None:
                daemon_ok, daemon_detail = db_freshness(self.gemelo_db, self.daemon_stale_s, 0, 0)
            else:
                daemon_ok, daemon_detail = self.daemon_health()
        else:
            daemon_ok, daemon_detail = False, "not running"

        if server_running:
            server_ok, server_detail = http_health(self.port, self.host, self.server_timeout)
        else:
            server_ok, server_detail = False, "not running"

        return {
            "mode": self.forced_mode,
            "profile": self.profile.as_dict(),
            "kernel": {
                "kind": self.plan.kind,
                "daemon_flag": self.plan.daemon_flag,
                "write": str(self.plan.write),
                "read": str(self.plan.read),
                "note": self.plan.note,
            },
            "services": {
                "daemon": {"running": daemon_running, "healthy": daemon_ok, "detail": daemon_detail},
                "server": {"running": server_running, "healthy": server_ok, "detail": server_detail},
            },
            "units": units or None,
            "circuit": {
                "consecutive": self.circuit.consecutive,
                "open": self.circuit.opened_at is not None,
            },
            "last_audit": self.last_audit,
        }

    def once(self) -> int:
        result = self.cycle(start=True)
        print(json.dumps(result, ensure_ascii=False, default=str, indent=2))
        return 0 if result.get("ok") else 1

    def systemd_units(self) -> list[str]:
        return ["omnimind-gemelo-daemon.service", "omnimind-erika-server.service"]

    def _systemd_active(self, unit: str) -> bool:
        return subprocess.run(
            ["systemctl", "is-active", "--quiet", unit], capture_output=True,
            check=False,
        ).returncode == 0

    def _systemd_restart(self, unit: str) -> bool:
        return subprocess.run(
            ["systemctl", "restart", unit], capture_output=True, check=False
        ).returncode == 0

    def cycle_systemd(self, start: bool = True) -> dict[str, Any]:
        problems: list[str] = []
        for unit in self.systemd_units():
            if not self._systemd_active(unit):
                problems.append(f"{unit}: inactive")
                if self.circuit.allow():
                    self._systemd_restart(unit)
        # health checks directly (the units run the real services)
        if self.services in ("daemon", "both"):
            ok, detail = db_freshness(
                self.gemelo_db, self.daemon_stale_s, self.grace_s, time.time()
            )
            if not ok:
                problems.append(f"daemon health: {detail}")
                if self.circuit.allow():
                    self._systemd_restart("omnimind-gemelo-daemon.service")
        if self.services in ("server", "both"):
            ok, detail = http_health(self.port, self.host, self.server_timeout)
            if not ok:
                problems.append(f"server health: {detail}")
                if self.circuit.allow():
                    self._systemd_restart("omnimind-erika-server.service")
        audit = self.do_audit()
        if problems:
            self.circuit.record_failure()
        else:
            self.circuit.record_success()
        return {
            "ok": not problems and audit.get("ok") is not False,
            "problems": problems,
            "audit": audit.get("ok"),
            "mode": "systemd",
        }

    def _validated_env_output(self, out: Path, *, allow_cwd: bool) -> Path:
        """Resolve and confine an env output to trusted locations."""
        out = out.expanduser()
        if out.is_symlink():
            raise ValueError(f"env output must not be a symlink: {out}")
        parent = out.parent
        if parent.is_symlink():
            raise ValueError(f"env output parent must not be a symlink: {parent}")
        if not parent.is_dir():
            raise ValueError(f"env output parent directory does not exist: {parent}")
        if not os.access(parent, os.W_OK):
            raise PermissionError(f"env output parent is not writable: {parent}")
        if out.exists() and out.is_dir():
            raise ValueError(f"env output is a directory: {out}")
        resolved = out.resolve()
        roots = [Path("/etc/omnimind").resolve()]
        project_root = self.root.resolve()
        if project_root != Path(project_root.anchor):
            roots.append(project_root)
        if allow_cwd:
            cwd = Path.cwd().resolve()
            if cwd != Path(cwd.anchor):
                roots.append(cwd)
        for root in roots:
            try:
                resolved.relative_to(root)
                return resolved
            except ValueError:
                continue
        temp = Path(tempfile.gettempdir()).resolve()
        if _is_public_temp_path(resolved) and _has_private_component(resolved, temp):
            return resolved
        raise ValueError(
            "env output must be inside the project root, /etc/omnimind, "
            f"the working directory, or a private temporary directory: {resolved}"
        )

    def write_env(self, out: Path, *, allow_cwd: bool = True) -> None:
        target = self._validated_env_output(out, allow_cwd=allow_cwd)
        uvicorn_bin = os.getenv("OMNI_UVICORN_BIN", "uvicorn")
        content = f"""# Gerado por supervisor_erika.py em {time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime())}
OMNI_ENV_MODE={self.profile.mode}
OMNI_SYSTEMD={'1' if self.profile.systemd else '0'}
OMNI_KERNEL_MODE={self.kernel_mode}
OMNI_KERNEL_DAEMON_FLAG={self.plan.daemon_flag}
OMNI_KERNEL_TERNARY_WRITE={self.plan.write}
OMNI_KERNEL_TERNARY_READ={self.plan.read}
OMNI_PROJECT_ROOT={self.root}
OMNI_DAEMON_BIN={self.daemon_bin}
OMNI_UVICORN_BIN={uvicorn_bin}
OMNI_GEMELO_DB={self.gemelo_db}
OMNI_MACHINE_TERNARY_DB={self.machine_db}
OMNI_GEMELO_SHM={self.shm}
OMNI_ACT_VEC_DIR={self.act_dir}
OMNI_ERIKA_HOST={self.host}
OMNI_ERIKA_PORT={self.port}
"""
        target.write_text(content)
        LOG.info("env escrito: %s", target)


def build_arg_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(description="Supervisor dual-mode OmniMind (systemd/loop)")
    p.add_argument("command", choices=["run", "once", "status", "detect", "install-systemd", "write-env", "print-plan"])
    p.add_argument("--root", type=Path, default=ROOT)
    p.add_argument("--mode", choices=["auto", "systemd", "loop"], default="auto")
    p.add_argument("--services", choices=["daemon", "server", "both", "none"], default="both")
    p.add_argument("--daemon-bin", type=Path, default=None)
    p.add_argument("--gemelo-db", type=Path, default=None)
    p.add_argument("--machine-db", type=Path, default=None)
    p.add_argument("--shm", type=Path, default=None)
    p.add_argument("--act-dir", type=Path, default=None)
    p.add_argument("--kernel-write", type=Path, default=None)
    p.add_argument("--kernel-read", type=Path, default=None)
    p.add_argument("--kernel-mode", choices=["auto", "proc", "simulated", "off"], default="auto")
    p.add_argument("--allow-missing-kernel", action="store_true")
    p.add_argument("--interval", type=float, default=15.0)
    p.add_argument("--daemon-stale-s", type=float, default=90.0)
    p.add_argument("--grace-s", type=float, default=60.0)
    p.add_argument("--server-timeout", type=float, default=2.0)
    p.add_argument("--host", default="127.0.0.1")
    p.add_argument("--port", type=int, default=8081)
    p.add_argument("--upstream", default="")
    p.add_argument("--base-delay", type=float, default=5.0)
    p.add_argument("--max-delay", type=float, default=60.0)
    p.add_argument("--max-consecutive", type=int, default=5)
    p.add_argument("--open-s", type=float, default=60.0)
    p.add_argument("--no-audit", action="store_true")
    p.add_argument("--start-timeout", type=float, default=30.0)
    p.add_argument("--env-out", type=Path, default=None)
    p.add_argument("--no-start", action="store_true", help="install-systemd: não subir serviços")
    p.add_argument("--start", action="store_true", help="once: sobe brevemente os servidores, checa e encerra")
    return p


def _is_private_dir(path: Path) -> bool:
    """Return True when `path` is a directory owned by the current user with 0700."""
    try:
        st = path.stat()
    except OSError:
        return False
    return (
        stat.S_ISDIR(st.st_mode)
        and st.st_uid == os.geteuid()
        and (st.st_mode & 0o077) == 0
    )


def _is_public_temp_path(path: Path) -> bool:
    """Return True when `path` is below the system temporary directory."""
    try:
        temp = Path(tempfile.gettempdir()).resolve()
        resolved = path.resolve()
    except OSError:
        return False
    return resolved == temp or temp in resolved.parents


def _has_private_component(path: Path, stop: Path) -> bool:
    """Return True when path or a directory above it is private (0700)."""
    current = path if path.is_dir() else path.parent
    while True:
        if _is_private_dir(current):
            return True
        if current == stop or current.parent == current:
            return False
        current = current.parent


def _ensure_private_dir(path: Path) -> Path:
    """Create or validate a directory accessible only to the current user."""
    path = Path(path).expanduser()
    if path.is_symlink() or path.parent.is_symlink():
        raise ValueError(f"runtime directory path must not contain symlinks: {path}")
    path.mkdir(parents=True, exist_ok=True, mode=0o700)
    if path.is_symlink():
        raise ValueError(f"runtime directory must not be a symlink: {path}")
    try:
        st = path.stat()
    except OSError as exc:
        raise ValueError(f"cannot access runtime directory {path}: {exc}") from exc
    if not stat.S_ISDIR(st.st_mode):
        raise ValueError(f"not a directory: {path}")
    if st.st_uid != os.geteuid():
        raise PermissionError(f"runtime directory not owned by the current user: {path}")
    if st.st_mode & 0o077:
        path.chmod(0o700)
    return path


def _validate_shm_path(path: Path) -> Path:
    """Validate a caller-provided shared-memory path and resolve its parent."""
    path = Path(path).expanduser()
    if path.is_symlink():
        raise ValueError(f"--shm must not be a symlink: {path}")
    parent = path.parent.resolve()
    if not parent.is_dir():
        raise ValueError(f"--shm parent directory does not exist: {parent}")
    return parent / path.name


def resolve_paths(args: argparse.Namespace) -> dict[str, Path]:
    root = args.root
    if args.shm is not None:
        shm = _validate_shm_path(args.shm)
    else:
        shm_dir = _ensure_private_dir(root / "runtime_config" / "shm")
        shm = shm_dir / "omnimind_gemelo_observer.bin"
    return {
        "daemon_bin": args.daemon_bin
        or (root / "target/release/omnimind-gemelo-daemon")
        if (root / "target/release/omnimind-gemelo-daemon").exists()
        else (root / "target/debug/omnimind-gemelo-daemon"),
        "gemelo_db": args.gemelo_db or root / "data/monitor/sovereign_gemelo_runtime.sqlite",
        "machine_db": args.machine_db or root / "data/monitor/machine_ternary.sqlite",
        "shm": shm,
        "act_dir": args.act_dir or root / "data/monitor/activation_vectors",
    }


def make_supervisor(args: argparse.Namespace) -> Supervisor:
    paths = resolve_paths(args)
    mode = args.mode
    if mode == "auto":
        mode = detect_env().suggested_runner
    # Forçar loop quando o usuário pedir, mesmo em bare metal com systemd.
    return Supervisor(
        root=args.root,
        mode=mode,
        services=args.services,
        daemon_bin=paths["daemon_bin"],
        interval=args.interval,
        daemon_stale_s=args.daemon_stale_s,
        grace_s=args.grace_s,
        server_timeout=args.server_timeout,
        host=args.host,
        port=args.port,
        upstream=args.upstream,
        gemelo_db=paths["gemelo_db"],
        machine_db=paths["machine_db"],
        shm=paths["shm"],
        act_dir=paths["act_dir"],
        kernel_mode=args.kernel_mode,
        allow_missing_kernel=args.allow_missing_kernel,
        kernel_write=args.kernel_write,
        kernel_read=args.kernel_read,
        base_delay=args.base_delay,
        max_delay=args.max_delay,
        max_consecutive=args.max_consecutive,
        open_s=args.open_s,
        audit=True,
        no_audit=args.no_audit,
        start_timeout=args.start_timeout,
    )


def main() -> int:
    logging.basicConfig(
        level=logging.INFO,
        format="%(asctime)s %(levelname)s %(name)s: %(message)s",
    )
    args = build_arg_parser().parse_args()
    try:
        if args.command == "detect":
            print(json.dumps(detect_env().as_dict(), ensure_ascii=False, indent=2))
            return 0
        if args.command == "print-plan":
            sup = make_supervisor(args)
            print(
                json.dumps(
                    {
                        "profile": sup.profile.as_dict(),
                        "kernel": {
                            "kind": sup.plan.kind,
                            "daemon_flag": sup.plan.daemon_flag,
                            "write": str(sup.plan.write),
                            "read": str(sup.plan.read),
                            "note": sup.plan.note,
                        },
                        "daemon_cmd": build_daemon_cmd(
                            sup.daemon_bin, sup.root, sup.plan, sup.shm, sup.gemelo_db
                        ),
                        "services": args.services,
                    },
                    ensure_ascii=False,
                    indent=2,
                    default=str,
                )
            )
            return 0
        if args.command == "write-env":
            sup = make_supervisor(args)
            out = args.env_out or Path("erika.env")
            sup.write_env(out)
            return 0
        if args.command == "install-systemd":
            if os.geteuid() != 0:
                LOG.error("install-systemd requer root; use sudo ou escreva o env manualmente")
                return 2
            # Create only the fixed system configuration directory; never
            # mkdir a parent derived from a user-supplied --env-out path.
            Path("/etc/omnimind").mkdir(parents=True, exist_ok=True)
            sup = make_supervisor(args)
            env_out = args.env_out or Path("/etc/omnimind/erika-baremetal.env")
            sup.write_env(env_out, allow_cwd=False)
            unit_dir = Path("/etc/systemd/system")
            for unit in sup.systemd_units():
                src = ROOT / "deploy/systemd" / unit
                if not src.exists():
                    LOG.error("unidade não encontrada: %s", src)
                    return 2
                shutil.copy2(src, unit_dir / unit)
            subprocess.run(["systemctl", "daemon-reload"], check=False)
            if not args.no_start:
                for unit in sup.systemd_units():
                    subprocess.run(["systemctl", "enable", "--now", unit], check=False)
            LOG.info("systemd instalado (env: %s)", env_out)
            return 0
        sup = make_supervisor(args)
        sup.install_signal_handlers()
        if args.command == "status":
            print(json.dumps(sup.status(), ensure_ascii=False, indent=2, default=str))
            return 0
        if args.command == "once":
            if sup.forced_mode == "systemd":
                result = sup.cycle_systemd()
            else:
                result = sup.cycle(start=args.start)
            if args.start:
                # check in-isolation: never leave orphans behind
                sup.shutdown()
            print(json.dumps(result, ensure_ascii=False, default=str, indent=2))
            return 0 if result.get("ok") else 1
        if args.command == "run":
            if sup.forced_mode == "systemd":
                # systemd owns Restart=always; this loop is the audit/health
                # reconciler and must not exit after a single cycle.
                sup.install_signal_handlers()
                while not sup.stop_requested:
                    result = sup.cycle_systemd()
                    if not result.get("ok"):
                        LOG.warning("cycle systemd: %s", result.get("problems"))
                    time.sleep(sup.interval)
                return 0
            return sup.run_forever()
    except KernelModeError as exc:
        LOG.error("%s", exc)
        return 2
    except (ValueError, PermissionError) as exc:
        LOG.error("%s", exc)
        return 2
    except KeyboardInterrupt:
        sup.shutdown()
        return 0
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
