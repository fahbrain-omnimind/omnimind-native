#!/usr/bin/env python3
"""Strict runtime doctor for pinned requirements.

Checks every requirement is installed at the pinned version and runs a small
import smoke test.  It is deliberately fail-closed: a missing package, a version
mismatch or an unpinned requirement is a non-zero exit, never a silent warning.
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from importlib import metadata
from pathlib import Path
from typing import Any

NORMALIZE = re.compile(r"[-_.]+")


def normalize(name: str) -> str:
    return NORMALIZE.sub("-", name).lower()


def parse_requirements(path: Path) -> list[dict[str, Any]]:
    """Parse pinned requirements; return name/version/pinned for each line."""
    out: list[dict[str, Any]] = []
    for raw in path.read_text(encoding="utf-8").splitlines():
        line = raw.split("#", 1)[0].strip()
        if not line:
            continue
        # strip environment markers; this runtime file has none, but be explicit.
        line = line.split(";", 1)[0].strip()
        if "==" not in line:
            out.append({"name": line, "version": "", "pinned": False})
            continue
        name, version = line.split("==", 1)
        name = name.strip()
        version = version.split(";", 1)[0].strip()
        out.append({"name": name, "version": version, "pinned": True})
    return out


def installed_version(name: str) -> str | None:
    key = normalize(name)
    for dist in metadata.distributions():
        dist_name = dist.metadata.get("Name") or ""
        if normalize(dist_name) == key:
            return dist.version
    return None


IMPORT_ALIASES = {
    "agent-client-protocol": "agent_client_protocol",
    "faiss-cpu": "faiss",
    "pyphi": "pyphi",
    "sse-starlette": "sse_starlette",
    "scikit-learn": "sklearn",
    "sentence-transformers": "sentence_transformers",
    "torchvision": "torchvision",
    "torchaudio": "torchaudio",
    "huggingface_hub": "huggingface_hub",
    "pydantic": "pydantic",
    "fastapi": "fastapi",
    "uvicorn": "uvicorn",
    "httpx": "httpx",
    "numpy": "numpy",
    "pandas": "pandas",
    "pyarrow": "pyarrow",
    "scipy": "scipy",
    "psutil": "psutil",
    "pytest": "pytest",
    "pytest-asyncio": "pytest_asyncio",
    "black": "black",
    "safetensors": "safetensors",
    "accelerate": "accelerate",
    "bitsandbytes": "bitsandbytes",
    "tokenizers": "tokenizers",
    "transformers": "transformers",
}


def check_imports(requirements: list[dict[str, str]]) -> list[dict[str, Any]]:
    out: list[dict[str, Any]] = []
    for req in requirements:
        module = IMPORT_ALIASES.get(normalize(req["name"]))
        if not module:
            # Ruff is an executable, not an importable module; version is enough.
            if normalize(req["name"]) == "ruff":
                out.append(
                    {"module": None, "package": req["name"], "status": "skipped"}
                )
            continue
        try:
            __import__(module)
            out.append({"module": module, "package": req["name"], "status": "ok"})
        except Exception as exc:  # noqa: BLE001 - deliberate strict report
            out.append(
                {
                    "module": module,
                    "package": req["name"],
                    "status": "missing",
                    "error": f"{type(exc).__name__}: {exc}",
                }
            )
    return out


def pip_check() -> dict[str, Any]:
    try:
        proc = subprocess.run(
            [sys.executable, "-m", "pip", "check"],
            capture_output=True,
            text=True,
            timeout=120,
            check=False,
        )
    except Exception as exc:  # noqa: BLE001
        return {"ok": False, "output": f"{type(exc).__name__}: {exc}"}
    return {"ok": proc.returncode == 0, "output": (proc.stdout + proc.stderr).strip()}


def doctor(requirements: Path, strict_pip_check: bool = False) -> dict[str, Any]:
    reqs = parse_requirements(requirements)
    packages: list[dict[str, Any]] = []
    errors: list[str] = []
    for req in reqs:
        if not req["pinned"]:
            errors.append(f"unpinned requirement: {req['name']}")
            packages.append(
                {
                    "name": req["name"],
                    "required": "",
                    "installed": None,
                    "status": "unpinned",
                }
            )
            continue
        installed = installed_version(req["name"])
        if installed is None:
            packages.append(
                {
                    "name": req["name"],
                    "required": req["version"],
                    "installed": None,
                    "status": "missing",
                }
            )
            errors.append(f"missing: {req['name']}=={req['version']}")
        elif installed != req["version"]:
            packages.append(
                {
                    "name": req["name"],
                    "required": req["version"],
                    "installed": installed,
                    "status": "mismatch",
                }
            )
            errors.append(
                f"mismatch: {req['name']} required {req['version']}, installed {installed}"
            )
        else:
            packages.append(
                {
                    "name": req["name"],
                    "required": req["version"],
                    "installed": installed,
                    "status": "ok",
                }
            )
    imports = check_imports(reqs)
    for item in imports:
        if item["status"] == "missing":
            errors.append(f"import failed: {item['package']} ({item['module']})")
    checks = pip_check()
    if not checks["ok"] and strict_pip_check:
        errors.append("pip check failed")
    status = "ok" if not errors else "fail"
    return {
        "status": status,
        "python": sys.version,
        "executable": sys.executable,
        "requirements": str(requirements),
        "packages": packages,
        "imports": imports,
        "pip_check": checks,
        "errors": errors,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--requirements", default="requirements-runtime.txt", type=Path)
    parser.add_argument(
        "--json", action="store_true", help="emit machine-readable JSON"
    )
    parser.add_argument(
        "--strict-pip-check",
        action="store_true",
        help="fail when pip check reports broken dependencies (default: advisory)",
    )
    args = parser.parse_args()
    report = doctor(args.requirements, strict_pip_check=args.strict_pip_check)
    if args.json:
        print(json.dumps(report, ensure_ascii=False, indent=2))
    else:
        print(f"runtime: {report['status']}")
        print(f"python: {report['executable']}")
        print(f"requirements: {report['requirements']}")
        for item in report["packages"]:
            if item["status"] != "ok":
                print(
                    f"  {item['status']:8} {item['name']}: "
                    f"required={item['required'] or '-'} installed={item['installed'] or '-'}"
                )
        for item in report["imports"]:
            if item["status"] == "missing":
                print(f"  import missing: {item['package']} ({item['module']})")
        if not report["pip_check"]["ok"]:
            print(f"  pip check: FAIL\n{report['pip_check']['output']}")
        for error in report["errors"]:
            print(f"  error: {error}")
    return 0 if report["status"] == "ok" else 1


if __name__ == "__main__":
    raise SystemExit(main())
