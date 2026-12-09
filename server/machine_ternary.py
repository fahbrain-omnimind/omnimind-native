"""Non-binary ternary machine model for the Erika server.

Maps host telemetry to balanced trits {-1, 0, +1} with hysteresis bands and
combines axes with Kleene min (conservative: any negative makes the machine
negative; any zero without negative makes it unknown). This is the
"máquina não binária" counterpart of the 6-trit shadow verdict: the gêmeo
writes a tryte to the kernel, the machine model classifies the host that
runs it.

Ports the intent of (without copying code):
- `omni_worker/.../kernel_daemon/metastability.py` (GPU envelopes, tiers,
  CPU headroom/expandable cores)
- `omni_worker/.../server/quantized_loader.py` (VRAM tier buckets)

Persists one row per evaluation in `machine_ternary_state` (SQLite WAL
sibling of the gemelo DB, or an explicit path via OMNI_MACHINE_TERNARY_DB).
"""

from __future__ import annotations

import json
import os
import shutil
import sqlite3
import subprocess
import time
from pathlib import Path
from typing import Any, Optional

POS = 1
ZERO = 0
NEG = -1
TRIT_NAMES = {NEG: "neg", ZERO: "zero", POS: "pos"}

# (substring, TDP W, tjmax C) — same envelopes as metastability.py.
GPU_ENVELOPES: tuple[tuple[str, float, float], ...] = (
    ("L40S", 350.0, 90.0),
    ("A100", 400.0, 93.0),
    ("H100", 700.0, 92.0),
    ("V100", 300.0, 91.0),
    ("L4", 72.0, 90.0),
    ("T4", 70.0, 90.0),
    ("RTX 4090", 450.0, 90.0),
    ("RTX 3090", 350.0, 93.0),
)
DEFAULT_TDP_W = 160.0
DEFAULT_TJMAX_C = 87.0


def kleene_min(a: int, b: int) -> int:
    if a < 0 or b < 0:
        return NEG
    if a == 0 or b == 0:
        return ZERO
    return POS


def kleene_min_all(values: list[int]) -> int:
    out = POS
    for v in values:
        out = kleene_min(out, v)
    return out


def band_trit(value: float, warn: float, crit: float, high_is_bad: bool = True) -> int:
    """Hysteresis-free band: crit -> -1, warn -> 0, else +1."""
    if high_is_bad:
        if value >= crit:
            return NEG
        if value >= warn:
            return ZERO
        return POS
    if value <= crit:
        return NEG
    if value <= warn:
        return ZERO
    return POS


def tier_for_vram(vram_gb: Optional[float]) -> str:
    if not vram_gb or vram_gb <= 0:
        return "cpu"
    if vram_gb <= 6.0:
        return "tier0_edge"
    if vram_gb <= 16.0:
        return "tier1_t4"
    if vram_gb <= 48.0:
        return "tier2_l4"
    return "tier3_datacenter"


def gpu_envelope(name: Optional[str]) -> tuple[float, float, str]:
    if (t := os.getenv("OMNI_GPU_TDP_W")) and (j := os.getenv("OMNI_GPU_TJMAX_C")):
        try:
            return float(t), float(j), "env"
        except ValueError:
            pass
    upper = (name or "").upper()
    for key, tdp, tj in GPU_ENVELOPES:
        if key in upper:
            return tdp, tj, f"gpu:{key}"
    return DEFAULT_TDP_W, DEFAULT_TJMAX_C, "default"


def _read_text(path: str) -> Optional[str]:
    try:
        return Path(path).read_text()
    except OSError:
        return None


def read_cpu() -> dict[str, Any]:
    model = ""
    threads = 0
    cores: Optional[int] = None
    txt = _read_text("/proc/cpuinfo") or ""
    for line in txt.splitlines():
        if ":" in line:
            key, _, value = line.partition(":")
            key = key.strip()
            value = value.strip()
            if key == "model name":
                model = value
            elif key == "cpu cores":
                try:
                    cores = int(value)
                except ValueError:
                    pass
        if line.startswith("processor"):
            threads += 1
    load = _read_text("/proc/loadavg") or ""
    parts = load.split()
    load1 = float(parts[0]) if len(parts) > 0 else 0.0
    load5 = float(parts[1]) if len(parts) > 1 else 0.0
    load15 = float(parts[2]) if len(parts) > 2 else 0.0
    return {
        "model": model,
        "cores": cores or threads,
        "threads": threads,
        "load1": load1,
        "load5": load5,
        "load15": load15,
        "load_per_core": (load1 / threads) if threads else 0.0,
    }


def read_mem() -> dict[str, Optional[float]]:
    txt = _read_text("/proc/meminfo") or ""
    total = available = None
    for line in txt.splitlines():
        if line.startswith("MemTotal:"):
            total = int(line.split()[1]) / 1024.0 / 1024.0
        elif line.startswith("MemAvailable:"):
            available = int(line.split()[1]) / 1024.0 / 1024.0
    return {"total_gb": total, "available_gb": available}


def read_gpu() -> Optional[dict[str, Any]]:
    if not shutil.which("nvidia-smi"):
        return None
    try:
        out = subprocess.check_output(
            [
                "nvidia-smi",
                "--query-gpu=name,memory.total,memory.used,temperature.gpu,power.draw",
                "--format=csv,noheader,nounits",
            ],
            text=True,
            timeout=3,
        )
    except (subprocess.SubprocessError, OSError):
        return None
    line = out.strip().splitlines()
    if not line:
        return None
    cols = [c.strip() for c in line[0].split(",")]
    if len(cols) < 2:
        return None

    def num(i: int) -> Optional[float]:
        try:
            v = float(cols[i])
        except (IndexError, ValueError):
            return None
        return v if v >= 0 else None

    return {
        "name": cols[0],
        "vram_total_gb": (num(1) or 0.0) / 1024.0,
        "vram_used_gb": (num(2) or 0.0) / 1024.0,
        "temp_c": num(3),
        "power_w": num(4),
    }


def virt_info() -> dict[str, Any]:
    platform = os.getenv("OMNI_VIRT_PLATFORM")
    if platform:
        return {
            "platform": platform,
            "container": os.getenv("OMNI_VIRT_CONTAINER") == "1",
            "vm": os.getenv("OMNI_VIRT_VM") == "1",
        }
    container = Path("/.dockerenv").exists() or any(
        marker in (_read_text("/proc/1/cgroup") or "")
        for marker in ("docker", "kubepods", "containerd")
    )
    vm = Path("/sys/hypervisor/type").exists() or Path("/proc/xen").exists()
    return {
        "platform": "container" if container else ("vm" if vm else None),
        "container": container,
        "vm": vm,
    }


def evaluate(db_path: Optional[Path] = None) -> dict[str, Any]:
    """Build the machine ternary state and optionally persist it."""
    cpu = read_cpu()
    mem = read_mem()
    gpu = read_gpu()
    vram_total = (gpu or {}).get("vram_total_gb")
    vram_used = (gpu or {}).get("vram_used_gb")
    temp = (gpu or {}).get("temp_c")
    power = (gpu or {}).get("power_w")
    tdp, tjmax, env_src = gpu_envelope((gpu or {}).get("name"))

    vram_ratio = (vram_used / vram_total) if vram_total else None
    ram_total = mem.get("total_gb")
    ram_used_ratio = None
    if ram_total and mem.get("available_gb") is not None:
        ram_used_ratio = 1.0 - (mem["available_gb"] or 0.0) / ram_total

    cpu_warn = float(os.getenv("OMNI_CPU_WARN", "0.70"))
    cpu_crit = float(os.getenv("OMNI_CPU_CRIT", "0.90"))
    vram_warn = float(os.getenv("OMNI_VRAM_WARN", "0.85"))
    vram_crit = float(os.getenv("OMNI_VRAM_CRIT", "0.95"))
    temp_warn = tjmax * float(os.getenv("OMNI_TEMP_WARN", "0.85"))
    temp_crit = tjmax * float(os.getenv("OMNI_TEMP_CRIT", "0.95"))
    power_warn = tdp * float(os.getenv("OMNI_POWER_WARN", "0.85"))
    power_crit = tdp * float(os.getenv("OMNI_POWER_CRIT", "0.95"))
    ram_warn = float(os.getenv("OMNI_RAM_WARN", "0.85"))
    ram_crit = float(os.getenv("OMNI_RAM_CRIT", "0.95"))

    def axis_or_unknown(
        value: Optional[float], warn: float, crit: float, high_is_bad: bool = True
    ) -> int:
        return band_trit(value, warn, crit, high_is_bad) if value is not None else ZERO

    axes = {"cpu": axis_or_unknown(cpu["load_per_core"], cpu_warn, cpu_crit)}
    # VRAM/thermal/power only exist with a GPU; missing values are UNKNOWN (0),
    # never POSITIVE. Without a GPU those axes are not applicable and excluded.
    if gpu:
        axes["vram"] = axis_or_unknown(vram_ratio, vram_warn, vram_crit)
        axes["thermal"] = axis_or_unknown(temp, temp_warn, temp_crit)
        axes["power"] = axis_or_unknown(power, power_warn, power_crit)
    axes["ram"] = axis_or_unknown(ram_used_ratio, ram_warn, ram_crit)
    health = kleene_min_all(list(axes.values()))
    cycle_budget = float(os.getenv("OMNI_CYCLE_BUDGET_S", "10.0"))

    state = {
        "ts": time.time(),
        "machine_tier": tier_for_vram(vram_total),
        "health": health,
        "health_name": TRIT_NAMES[health],
        "axes": axes,
        "axis_names": {k: TRIT_NAMES[v] for k, v in axes.items()},
        "cpu": cpu,
        "ram": mem,
        "gpu": gpu,
        "envelope": {
            "gpu_tdp_w": tdp,
            "gpu_tjmax_c": tjmax,
            "source": env_src,
            "cycle_budget_s": cycle_budget,
        },
        "virtualization": virt_info(),
        "derived": {
            "vram_ratio": vram_ratio,
            "ram_used_ratio": ram_used_ratio,
            "expandable_cores": max(0, cpu["cores"] - int(cpu["load_per_core"] + 0.999)),
        },
    }
    if db_path is not None:
        persist(db_path, state)
    return state


MIGRATIONS: tuple[tuple[int, str, str], ...] = (
    (1, "baseline_machine_ternary_state", ""),
)


def _apply_migrations(conn: sqlite3.Connection) -> None:
    """Record/apply schema migrations; never edit an already applied version."""
    conn.execute(
        "CREATE TABLE IF NOT EXISTS _migrations ("
        "version INTEGER PRIMARY KEY,"
        " name TEXT NOT NULL,"
        " applied_at REAL NOT NULL)"
    )
    for version, name, sql in MIGRATIONS:
        applied = conn.execute(
            "SELECT COUNT(*) FROM _migrations WHERE version = ?", (version,)
        ).fetchone()[0]
        if applied == 0:
            if sql.strip():
                conn.executescript(sql)
            conn.execute(
                "INSERT INTO _migrations (version, name, applied_at) VALUES (?, ?, ?)",
                (version, name, time.time()),
            )
    max_version = max((v for v, _, _ in MIGRATIONS), default=0)
    conn.execute(f"PRAGMA user_version = {int(max_version)}")


def _ensure_schema(conn: sqlite3.Connection) -> None:
    conn.execute(
        "CREATE TABLE IF NOT EXISTS machine_ternary_state ("
        "id INTEGER PRIMARY KEY AUTOINCREMENT,"
        " ts REAL NOT NULL,"
        " machine_tier TEXT NOT NULL,"
        " health INTEGER NOT NULL,"
        " axes_json TEXT NOT NULL,"
        " payload_json TEXT NOT NULL)"
    )
    _apply_migrations(conn)
    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_machine_ternary_state_ts "
        "ON machine_ternary_state(ts)"
    )


def persist(db_path: Path, state: dict[str, Any]) -> None:
    db_path.parent.mkdir(parents=True, exist_ok=True)
    conn = sqlite3.connect(db_path, timeout=10)
    try:
        conn.execute("PRAGMA journal_mode=WAL;")
        _ensure_schema(conn)
        conn.execute(
            "INSERT INTO machine_ternary_state "
            "(ts, machine_tier, health, axes_json, payload_json) "
            "VALUES (?1, ?2, ?3, ?4, ?5)",
            (
                state["ts"],
                state["machine_tier"],
                state["health"],
                json.dumps(state["axis_names"], ensure_ascii=False),
                json.dumps(state, ensure_ascii=False, default=str),
            ),
        )
        conn.commit()
    finally:
        conn.close()


def last(db_path: Path, limit: int = 10) -> list[dict[str, Any]]:
    if not db_path.exists():
        return []
    conn = sqlite3.connect(f"file:{db_path}?mode=ro", uri=True, timeout=5)
    conn.row_factory = sqlite3.Row
    try:
        rows = conn.execute(
            "SELECT * FROM machine_ternary_state ORDER BY id DESC LIMIT ?", (limit,)
        ).fetchall()
    except sqlite3.Error:
        return []
    finally:
        conn.close()
    out = []
    for row in rows:
        item = dict(row)
        for key in ("axes_json", "payload_json"):
            if key in item and isinstance(item[key], str):
                try:
                    item[key] = json.loads(item[key])
                except json.JSONDecodeError:
                    pass
        out.append(item)
    return out
