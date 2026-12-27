#!/usr/bin/env python3
"""Generate one systemd unit per OmniMind runtime service from the manifest.

Does not install or start anything. The installer uses the generated files;
this keeps unit paths parameterized by --state-dir/--run-root instead of
hardcoding /content or /home/fahbrain.
"""
from __future__ import annotations

import argparse
import re
import subprocess
import sys
from pathlib import Path

SCRIPT_DIR = Path(__file__).resolve().parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

from omnimind_runtime_manifest import expand_runtime_expr  # noqa: E402
from path_safety import temp_root  # noqa: E402  (script dir must be importable)


def manifest_run_root(root: Path) -> Path:
    """Canonical runtime root declared by runtime/manifest.yaml.

    Falls back to the private temp root from path_safety when the manifest
    does not declare one, so no shared temporary directory is hardcoded here.
    """
    try:
        text = (root / "runtime" / "manifest.yaml").read_text(encoding="utf-8")
    except OSError:
        return temp_root() / "run"
    for line in text.splitlines():
        key, sep, value = line.partition(":")
        if sep and key.strip() == "runtime_root" and value.strip():
            raw = value.strip().strip('"').strip("'")
            expanded = expand_runtime_expr(raw)
            if expanded:
                return Path(expanded).expanduser()
    return temp_root() / "run"


def manifest_rows(root: Path) -> list[list[str]]:
    script = root / "scripts" / "omnimind_runtime_manifest.py"
    if not script.is_file():
        raise SystemExit(f"manifest reader ausente: {script}")
    proc = subprocess.run(
        [sys.executable, str(script), "--root", str(root), "list"],
        check=True,
        capture_output=True,
        text=True,
    )
    rows = []
    for line in proc.stdout.splitlines():
        cols = line.split("\t")
        if len(cols) >= 10:
            rows.append(cols[:10])
    return rows


def unit_for(row: list[str], root: Path, run_root: Path, target_dir: Path) -> str | None:
    run_id, crate, service, kind, status, binary, _source, _db, _metrics, args = row
    if status != "present" or not run_id or run_id == "-" or not binary or binary == "-":
        return None
    run_id = run_id.strip()
    service = (service or run_id).strip()
    run_dir = run_root / run_id
    args = expand_runtime_expr(args)
    args = re.sub(r"--state-dir\s+\S+", f"--state-dir {run_dir}", args)
    args = args.replace(str(manifest_run_root(root)), str(run_root))
    if "--state-dir" not in args:
        args = (args + f" --state-dir {run_dir}").strip()
    exec_start = f"{target_dir}/release/{binary} {args}".strip()
    return f"""[Unit]
Description=OmniMind {run_id} ({service})
Documentation=file://{root}/docs/design/RUNTIME_VM.md
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
WorkingDirectory={root}
Environment=OMNIMIND_ROOT={root}
Environment=OMNIMIND_RUN_ROOT={run_root}
Environment=OMNIMIND_STATE_DIR={run_root.parent}
ExecStart={exec_start}
Restart=always
RestartSec=2
KillSignal=SIGTERM
TimeoutStopSec=30
NoNewPrivileges=true
PrivateTmp=false

[Install]
WantedBy=multi-user.target
"""


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[1])
    ap.add_argument("--state-dir", type=Path, default=Path.home() / ".local/share/omnimind")
    ap.add_argument("--run-root", type=Path, default=None)
    ap.add_argument("--target-dir", type=Path, default=None)
    ap.add_argument("--out", type=Path, required=True)
    args = ap.parse_args()
    root = args.root.resolve()
    run_root = (args.run_root or (args.state_dir / "run")).resolve()
    target_dir = (args.target_dir or (root / "target")).resolve()
    args.out.mkdir(parents=True, exist_ok=True)
    count = 0
    for row in manifest_rows(root):
        text = unit_for(row, root, run_root, target_dir)
        if text is None:
            continue
        run_id = re.sub(r"[^A-Za-z0-9_.-]+", "-", row[0].strip())
        path = args.out / f"omnimind-{run_id}.service"
        path.write_text(text, encoding="utf-8")
        path.chmod(0o644)
        count += 1
        print(path)
    print(f"generated={count} out={args.out}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
