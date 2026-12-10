#!/usr/bin/env python3
"""Parameterize hardcoded OmniMind systemd units.

The live deployment uses absolute paths under /home/fahbrain/projects/omnimind,
User/Group=fahbrain, a .venv and PYTHONPATH in dozens of units.  This script
copies such units to an output directory with systemd specifiers (%h, %u), an
optional EnvironmentFile and OMNIMIND_ROOT/OMNIMIND_VENV/OMNIMIND_LOGS instead
of literals.  It never writes to the source tree and never enables/starts a
unit.

Usage:
  python3 scripts/parameterize_systemd.py --list
  python3 scripts/parameterize_systemd.py --check --source-root /path/to/live
  python3 scripts/parameterize_systemd.py \
      --source-root /path/to/live \
      --output-dir /tmp/omnimind-parameterized \
      --verify

The generated units are drop-in candidates, not live replacements: review the
manifest and run systemd-analyze verify before installing anything.
"""

from __future__ import annotations

import argparse
import csv
import difflib
import os
import re
import shutil
import subprocess
import sys
from collections.abc import Iterable, Iterator
from dataclasses import dataclass, field
from pathlib import Path

DEFAULT_HOME = "/home/fahbrain"
DEFAULT_PROJECT_SUBPATH = "projects/omnimind"
ENV_FILE_NAME = "omnimind.env"
# The 35-unit scope from the porting matrix: the four deployment directories
# plus the one maintenance unit.  --all scans the whole live tree (47 matches).
DEFAULT_SUBDIRS = (
    "scripts/systemd",
    "scripts/services",
    "systemd/units",
    "config/systemd",
    "scripts/maintenance",
)
HARD_VERIFY_RE = re.compile(
    r"unknown key name|invalid|failed to parse|parse error|illegal|cannot parse",
    re.IGNORECASE,
)


@dataclass(frozen=True)
class Context:
    home: str
    project: str
    venv: str

    @classmethod
    def from_args(cls, home: str, project: str | None) -> Context:
        home = os.path.abspath(os.path.expanduser(home))
        project = os.path.abspath(
            os.path.expanduser(project or f"{home}/{DEFAULT_PROJECT_SUBPATH}")
        )
        return cls(home=home, project=project, venv=f"{project}/.venv")


@dataclass
class UnitResult:
    source: Path
    generated: Path | None
    relative: str
    text: str
    parameterized: str
    warnings: list[str] = field(default_factory=list)
    features: list[str] = field(default_factory=list)


def is_hardcoded_unit(text: str, ctx: Context) -> bool:
    """The 35-unit criterion: all four markers at once."""
    return (
        ctx.home in text
        and re.search(r"^\s*(User|Group)\s*=\s*fahbrain\s*$", text, re.MULTILINE)
        is not None
        and ".venv" in text
        and "PYTHONPATH" in text
    )


def logical_lines(text: str) -> Iterator[tuple[str, int]]:
    """Yield (logical_line, start_line) joining backslash continuations."""
    lines = text.splitlines()
    i = 0
    while i < len(lines):
        raw = lines[i]
        stripped = raw.strip()
        if (
            stripped.endswith("\\")
            and not stripped.startswith("#")
            and not stripped.startswith(";")
        ):
            buf = stripped[:-1]
            j = i + 1
            while j < len(lines) and lines[j].strip().endswith("\\"):
                buf += " " + lines[j].strip()[:-1]
                j += 1
            if j < len(lines):
                buf += " " + lines[j].strip()
                j += 1
            yield buf, i + 1
            i = j
        else:
            yield stripped, i + 1
            i += 1


def split_directive(logical: str) -> tuple[str, str, str] | None:
    """Return ('section', name, '') or ('directive', key, value) or None."""
    s = logical.strip()
    if not s or s.startswith(("#", ";")):
        return None
    if s.startswith("[") and s.endswith("]"):
        return "section", s, ""
    if "=" not in s:
        return None
    key, value = s.split("=", 1)
    return "directive", key.strip(), value.strip()


def _replace_root(value: str, ctx: Context, specifier: str = "%h") -> str:
    """Replace the deployment root with a systemd specifier path."""
    root = f"{specifier}/projects/omnimind"
    return value.replace(ctx.project, root).replace(ctx.home, specifier)


def _prefix_venv(command: str) -> str:
    """systemd requires the first argv to be absolute; env is the launcher."""
    if command.startswith("/usr/bin/env "):
        return command
    if command.startswith("${OMNIMIND_VENV}/bin/"):
        return "/usr/bin/env " + command
    return command


def parameterize_exec(value: str, ctx: Context, warnings: list[str]) -> str:
    # The three bash -c wrappers use `source .../activate && cd ... && python`.
    # Rewrite them as a direct venv invocation so no quoting/expansion ambiguity
    # remains.  Only the simple `python <relative-script> [args]` form is handled;
    # anything else falls through to literal replacement + warning.
    m = re.match(
        r"^/bin/bash -c 'source (?P<venv>\S+/\.venv)/bin/activate "
        r"&& cd (?P<root>\S+) && (?P<cmd>.*)'$",
        value,
    )
    if m:
        cmd = m.group("cmd")
        pm = re.match(r"^(python3?)\s+(?P<script>/\S+|\S+)(?P<rest>.*)$", cmd)
        if pm:
            py = pm.group(1)
            script = pm.group("script")
            if not script.startswith("/"):
                script = "${OMNIMIND_ROOT}/" + script
            return _prefix_venv(
                f"${{OMNIMIND_VENV}}/bin/{py} {script}{pm.group('rest')}"
            )
        warnings.append(
            "bash -c wrapper not in the simple source/cd/python form; "
            "inspect the generated ExecStart manually"
        )

    v = value.replace(f"{ctx.venv}/bin/", "${OMNIMIND_VENV}/bin/")
    v = v.replace(f"{ctx.project}/", "${OMNIMIND_ROOT}/")
    v = v.replace(ctx.home, "%h")
    return _prefix_venv(v)


def parameterize_path(value: str, ctx: Context) -> str:
    return _replace_root(value, ctx, specifier="%h")


def parameterize_redirection(value: str, ctx: Context) -> str:
    m = re.match(r"^(append:|file:|truncate:)(.*)$", value)
    if m:
        return m.group(1) + parameterize_path(m.group(2), ctx)
    return value


def parameterize_path_list(value: str, ctx: Context) -> str:
    # Space-separated path list (ReadWritePaths=, etc.).  Paths with embedded
    # spaces would need quoting; none of the 35 units have that.
    return " ".join(
        parameterize_path(part, ctx) if part.startswith("/") else part
        for part in value.split(" ")
    )


def parameterize_documentation(value: str, ctx: Context) -> str:
    return _replace_root(value, ctx, specifier="%h")


def parameterize_environment_file(value: str, ctx: Context) -> str:
    prefix = "-" if value.startswith("-") else ""
    path = value[1:] if prefix else value
    return prefix + parameterize_path(path, ctx)


def _strip_quotes(value: str) -> tuple[str, str]:
    if len(value) >= 2 and value[0] == value[-1] and value[0] in "\"'":
        return value[0], value[1:-1]
    return "", value


def parameterize_environment(value: str, ctx: Context, warnings: list[str]) -> str:
    quote, inner = _strip_quotes(value)
    if "=" not in inner:
        return value
    key, val = inner.split("=", 1)
    key = key.strip()
    val = val.strip()
    new_val = val

    if key in {
        "OMNIMIND_ROOT",
        "OMNIMIND_WORKSPACE",
        "OMNIMIND_PROJECT_ROOT",
        "PROJECT_ROOT",
    }:
        new_val = "%h/projects/omnimind"
    elif key == "VIRTUAL_ENV":
        new_val = "%h/projects/omnimind/.venv"
    elif key == "PYTHONPATH":
        new_val = val.replace(ctx.project, "%h/projects/omnimind").replace(
            ctx.home, "%h"
        )
    elif key == "PATH":
        parts = val.split(":")
        if parts and parts[0] == f"{ctx.venv}/bin":
            parts[0] = "%h/projects/omnimind/.venv/bin"
        new_val = ":".join(parts)
    else:
        new_val = (
            val.replace(
                f"{ctx.project}/data/federation/signals",
                "%h/projects/omnimind/data/federation/signals",
            )
            .replace(
                f"{ctx.project}/data/federation/cloud_queue",
                "%h/projects/omnimind/data/federation/cloud_queue",
            )
            .replace(ctx.project, "%h/projects/omnimind")
            .replace(ctx.home, "%h")
            .replace("/run/user/1000", "/run/user/%U")
        )

    if re.search(r"\$\{?[A-Za-z_][A-Za-z0-9_]*\}?", val):
        warnings.append(
            f"Environment {key} contains a variable reference; "
            "systemd does not expand variables in Environment= (pre-existing)"
        )

    if not quote and any(ch.isspace() for ch in new_val):
        quote = '"'
    return f"{quote}{key}={new_val}{quote}"


def process_unit(text: str, ctx: Context) -> tuple[str, list[str], list[str]]:
    warnings: list[str] = []
    features: list[str] = []

    has_user = re.search(r"^\s*User\s*=\s*fahbrain\s*$", text, re.MULTILINE) is not None
    has_group = (
        re.search(r"^\s*Group\s*=\s*fahbrain\s*$", text, re.MULTILINE) is not None
    )
    if not has_user:
        warnings.append("no User=fahbrain; %u substitution skipped/verified manually")
    if has_user and not has_group:
        features.append("user-only (no Group)")

    out: list[str] = []
    flags = {"omni_root": False, "venv": False, "logs": False, "envfile": False}
    execstart_bash_original = False
    execstart_bash_generated = False

    for logical, _lineno in logical_lines(text):
        parsed = split_directive(logical)
        if parsed is None:
            out.append(logical)
            continue
        kind, key, value = parsed
        if kind == "section":
            key[1:-1]
            out.append(key)
            continue

        k = key.lower()
        if k == "user" or k == "group":
            value = "%u" if value == "fahbrain" else value.replace("fahbrain", "%u")
        elif k in {
            "execstart",
            "execstartpre",
            "execstartpost",
            "execreload",
            "execstop",
        }:
            original_value = value
            value = parameterize_exec(value, ctx, warnings)
            if k == "execstart" and "bash -c" in original_value:
                execstart_bash_original = True
            if k == "execstart" and "bash -c" in value:
                execstart_bash_generated = True
        elif k == "workingdirectory":
            value = parameterize_path(value, ctx)
        elif k in {"standardoutput", "standarderror"}:
            value = parameterize_redirection(value, ctx)
        elif k in {
            "readwritepaths",
            "readonlypaths",
            "inaccessiblepaths",
            "bindpaths",
            "bindreadonlypaths",
            "execpaths",
            "noexecpaths",
        }:
            value = parameterize_path_list(value, ctx)
        elif k == "documentation":
            value = parameterize_documentation(value, ctx)
        elif k == "environmentfile":
            value = parameterize_environment_file(value, ctx)
            flags["envfile"] = True
        elif k == "environment":
            value = parameterize_environment(value, ctx, warnings)
            # Track whether a useful default already exists.
            if re.match(r'^"?OMNIMIND_ROOT=', value):
                flags["omni_root"] = True
            if re.match(r'^"?OMNIMIND_VENV=', value):
                flags["venv"] = True
            if re.match(r'^"?OMNIMIND_LOGS=', value):
                flags["logs"] = True
        elif (
            k == "execstartpre" and "build_campaign_scientific_coverage_audit" in value
        ):
            features.append("ExecStartPre")

        out.append(f"{key}={value}")

    # Insert defaults before [Install] when present, otherwise at EOF.
    install_idx = next(
        (i for i, line in enumerate(out) if line.strip() == "[Install]"), None
    )
    insert_at = install_idx if install_idx is not None else len(out)

    block: list[str] = []
    if not flags["omni_root"]:
        block.append("Environment=OMNIMIND_ROOT=%h/projects/omnimind")
    if not flags["venv"]:
        block.append("Environment=OMNIMIND_VENV=%h/projects/omnimind/.venv")
    if not flags["logs"]:
        block.append("Environment=OMNIMIND_LOGS=%h/projects/omnimind/logs")
    block.append(f"EnvironmentFile=-%h/projects/omnimind/{ENV_FILE_NAME}")

    if block:
        out[insert_at:insert_at] = block

    # Normalize a possible empty line before [Install] introduced by insertion.
    text_out = "\n".join(out) + "\n"
    if execstart_bash_original and not execstart_bash_generated:
        features.append("bash -c wrapper rewritten")
    elif execstart_bash_original and execstart_bash_generated:
        features.append("bash -c wrapper")
    exec_count = len(re.findall(r"^[ \t]*ExecStart=", text_out, re.MULTILINE))
    if exec_count > 1:
        features.append(f"multiple ExecStart ({exec_count})")
    if "ReadWritePaths=" in text_out:
        features.append("ReadWritePaths")
    if "EnvironmentFile=" in text_out:
        features.append("EnvironmentFile")
    if "XDG_RUNTIME_DIR=/run/user/%U" in text_out:
        features.append("XDG_RUNTIME_DIR -> /run/user/%U")
    if "OMNIMIND_WRITABLE_DIRS=" in text_out:
        features.append("OMNIMIND_WRITABLE_DIRS")
    return text_out, warnings, features


def discover_units(
    source_root: Path,
    ctx: Context,
    subdirs: Iterable[str] | None = None,
) -> list[Path]:
    roots = [source_root / d for d in subdirs] if subdirs else [source_root]
    units: list[Path] = []
    skip_parts = {
        ".git",
        ".venv",
        ".venv-runtime",
        "__pycache__",
        "node_modules",
        "zenodo_packs",
    }
    for root in roots:
        if not root.is_dir():
            continue
        for dirpath, dirnames, filenames in os.walk(root):
            dirnames[:] = [d for d in dirnames if d not in skip_parts]
            for name in filenames:
                if not name.endswith((".service", ".timer")):
                    continue
                path = Path(dirpath) / name
                try:
                    text = path.read_text(encoding="utf-8", errors="replace")
                except OSError:
                    continue
                if is_hardcoded_unit(text, ctx):
                    units.append(path)
    return sorted(set(units))


def build_manifest_row(result: UnitResult, ctx: Context) -> dict[str, object]:
    text = result.parameterized
    return {
        "source": str(result.source),
        "generated": str(result.generated) if result.generated else "",
        "unit": result.source.stem,
        "features": ";".join(result.features),
        "warnings": ";".join(result.warnings),
        "has_user_u": "User=%u" in text,
        "has_group_u": "Group=%u" in text,
        "has_omni_root": "OMNIMIND_ROOT=" in text,
        "has_omni_venv": "OMNIMIND_VENV=" in text,
        "has_omni_logs": "OMNIMIND_LOGS=" in text,
        "has_envfile": "EnvironmentFile=" in text,
        "remaining_home_literals": str(len(re.findall(re.escape(ctx.home), text))),
        "remaining_project_literals": str(
            len(re.findall(re.escape(ctx.project), text))
        ),
        "remaining_venv_exec_literals": str(len(re.findall(r"\.venv/bin/", text))),
    }


def verify_unit(path: Path) -> tuple[list[str], str]:
    """Return normalized hard errors and raw output for one unit."""
    if not shutil.which("systemd-analyze"):
        return [], "systemd-analyze not found"
    proc = subprocess.run(
        ["systemd-analyze", "verify", str(path)],
        check=False,
        capture_output=True,
        text=True,
    )
    output = (proc.stdout or "") + (proc.stderr or "")
    hard: list[str] = []
    for line in output.splitlines():
        if HARD_VERIFY_RE.search(line):
            hard.append(re.sub(r"^[^:]*:\d+:\s*", "", line))
    return hard, output


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument(
        "--source-root", default="/content/omnimind-kilombo-sovereign-live", type=Path
    )
    parser.add_argument(
        "--output-dir",
        type=Path,
        help="write mirrored parameterized units and manifest.csv here",
    )
    parser.add_argument(
        "--unit",
        action="append",
        default=[],
        help="limit to paths/basenames containing this substring (repeatable)",
    )
    parser.add_argument(
        "--all",
        action="store_true",
        help="scan the whole source tree instead of the 35-unit scope",
    )
    parser.add_argument(
        "--list", action="store_true", help="list the hardcoded units and exit"
    )
    parser.add_argument(
        "--check",
        action="store_true",
        help="report how many units match; write nothing",
    )
    parser.add_argument(
        "--dry-run", action="store_true", help="print unified diffs, write nothing"
    )
    parser.add_argument(
        "--verify",
        action="store_true",
        help="run systemd-analyze verify on generated units",
    )
    parser.add_argument(
        "--force", action="store_true", help="overwrite existing output files"
    )
    parser.add_argument(
        "--home", default=DEFAULT_HOME, help=f"home directory (default: {DEFAULT_HOME})"
    )
    parser.add_argument(
        "--project",
        default=None,
        help=f"project root (default: <home>/{DEFAULT_PROJECT_SUBPATH})",
    )
    args = parser.parse_args(argv)

    ctx = Context.from_args(args.home, args.project)
    source_root = args.source_root.resolve()
    if not source_root.is_dir():
        print(f"error: source root not found: {source_root}", file=sys.stderr)
        return 2

    subdirs = None if args.all else DEFAULT_SUBDIRS
    units = discover_units(source_root, ctx, subdirs)
    if not args.all:
        print(
            f"scope: 35-unit deployment dirs (use --all for the whole tree: {len(discover_units(source_root, ctx, None))} matches)"
        )
    if args.unit:
        wanted = args.unit
        units = [u for u in units if any(w in str(u) for w in wanted)]

    if args.list:
        print(f"# {len(units)} hardcoded units under {source_root}")
        for u in units:
            print(u.relative_to(source_root))
        return 0

    if args.check:
        print(f"{len(units)} units match the four markers")
        return 0 if units else 1

    if not args.output_dir and not (args.list or args.check or args.dry_run):
        print(
            "error: --output-dir is required unless --list/--check/--dry-run",
            file=sys.stderr,
        )
        return 2

    output_dir = args.output_dir.resolve() if args.output_dir else None
    if (
        output_dir is not None
        and output_dir.exists()
        and any(output_dir.iterdir())
        and not args.force
        and not args.dry_run
    ):
        print(
            f"error: output dir not empty: {output_dir} (use --force or --dry-run)",
            file=sys.stderr,
        )
        return 2

    results: list[UnitResult] = []
    for src in units:
        text = src.read_text(encoding="utf-8", errors="replace")
        parameterized, warnings, features = process_unit(text, ctx)
        rel = str(src.relative_to(source_root))
        if args.dry_run:
            display_generated = (
                (output_dir / rel) if output_dir else Path(f"<dry-run>/{rel}")
            )
            diff = difflib.unified_diff(
                text.splitlines(),
                parameterized.splitlines(),
                fromfile=str(src),
                tofile=str(display_generated),
                lineterm="",
            )
            print("\n".join(diff))
            results.append(
                UnitResult(src, None, rel, text, parameterized, warnings, features)
            )
            continue
        assert output_dir is not None
        generated = output_dir / rel
        generated.parent.mkdir(parents=True, exist_ok=True)
        if generated.exists() and not args.force:
            print(
                f"error: refusing to overwrite {generated} (use --force)",
                file=sys.stderr,
            )
            return 2
        generated.write_text(parameterized, encoding="utf-8")
        results.append(
            UnitResult(src, generated, rel, text, parameterized, warnings, features)
        )

    manifest_path = output_dir / "manifest.csv" if output_dir is not None else None
    if manifest_path is not None and not args.dry_run:
        with manifest_path.open("w", encoding="utf-8", newline="") as fh:
            writer = csv.DictWriter(
                fh,
                fieldnames=[
                    "source",
                    "generated",
                    "unit",
                    "features",
                    "warnings",
                    "has_user_u",
                    "has_group_u",
                    "has_omni_root",
                    "has_omni_venv",
                    "has_omni_logs",
                    "has_envfile",
                    "remaining_home_literals",
                    "remaining_project_literals",
                    "remaining_venv_exec_literals",
                ],
            )
            writer.writeheader()
            for r in results:
                writer.writerow(build_manifest_row(r, ctx))

    print(
        f"{len(results)} unit(s) processed; output: {output_dir if not args.dry_run else '(dry run)'}"
    )
    for r in results:
        status = "OK" if not r.warnings else "WARN"
        print(
            f"  {status} {r.relative}"
            + (f" — {'; '.join(r.warnings)}" if r.warnings else "")
        )

    if args.verify and not args.dry_run:
        print("\nverification (syntax errors compared with source):")
        any_new = False
        for r in results:
            if r.generated is None:
                continue
            gen_hard, _ = verify_unit(r.generated)
            src_hard, _ = verify_unit(r.source)
            new = sorted(set(gen_hard) - set(src_hard))
            common = sorted(set(gen_hard) & set(src_hard))
            if new:
                any_new = True
                print(f"  NEW-ERROR {r.relative}")
                for line in new:
                    print(f"    {line}")
            elif common:
                print(f"  PRE-EXISTING {r.relative} ({len(common)} same as source)")
            else:
                print(f"  OK {r.relative}")
        if any_new:
            return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
