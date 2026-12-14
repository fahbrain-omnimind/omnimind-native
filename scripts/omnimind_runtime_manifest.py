#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Manifest reader, query and validator for the omnimind VM runtime.

The canonical file is ``runtime/manifest.yaml``.  PyYAML is used when it is
importable; otherwise a strict parser for the small YAML subset used by this
manifest is used (mappings, ``- key: value`` list items, null/bool/int,
single-line quoted strings and inline ``[a, b]`` lists).  The fallback exists
because the execution VM ships python3 without PyYAML and the runtime layer
must not depend on network installs.

Commands
--------
    omnimind_runtime_manifest.py list [--json]
    omnimind_runtime_manifest.py get RUN_ID FIELD
    omnimind_runtime_manifest.py validate [--json] [--strict]

Exit codes: 0 ok; 1 validation errors / unknown query; 2 usage/parse error.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

SCRIPT_DIR = Path(__file__).resolve().parent
DEFAULT_ROOT = SCRIPT_DIR.parent
MANIFEST_REL = Path("runtime/manifest.yaml")

# path_safety lives next to this script; make it importable when the module is
# imported from the repo root as well as when it is executed as a CLI.
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

from path_safety import temp_root  # noqa: E402  (script dir must be importable)

# Canonical runtime root is declared once by runtime/manifest.yaml
# (runtime_root). The private temp root from path_safety is the fallback when
# it is not declared, so no shared temporary directory is hardcoded here.
DEFAULT_RUN_ROOT = temp_root() / "run"

REQUIRED_FIELDS = (
    "crate",
    "path",
    "kind",
    "wave",
    "owner",
    "service",
    "run_id",
    "binary",
    "binary_source",
    "service_args",
    "db_engine",
    "db_path",
    "db_wal",
    "metrics_path",
    "metrics_schema",
    "status",
    "status_reason",
)

VALID_STATUS = {"present", "absent", "not_applicable"}
VALID_KINDS = {"library", "service", "binding"}


# --------------------------------------------------------------------------
# YAML subset fallback
# --------------------------------------------------------------------------
def _strip_comment(line: str) -> str:
    quote = None
    out = []
    for i, ch in enumerate(line):
        if quote:
            out.append(ch)
            if ch == quote:
                quote = None
            continue
        if ch in ("'", '"'):
            quote = ch
            out.append(ch)
            continue
        if ch == "#" and (i == 0 or line[i - 1] in " \t"):
            break
        out.append(ch)
    return "".join(out).rstrip()


def _split_inline_list(inner: str) -> list[str]:
    parts, buf, quote = [], [], None
    for ch in inner:
        if quote:
            buf.append(ch)
            if ch == quote:
                quote = None
        elif ch in ("'", '"'):
            quote = ch
            buf.append(ch)
        elif ch == ",":
            parts.append("".join(buf).strip())
            buf = []
        else:
            buf.append(ch)
    if "".join(buf).strip():
        parts.append("".join(buf).strip())
    return parts


def _scalar(raw: str):
    s = raw.strip()
    if s == "" or s in ("null", "~"):
        return None
    if s in ("true", "True"):
        return True
    if s in ("false", "False"):
        return False
    if re.fullmatch(r"-?\d+", s):
        return int(s)
    if s.startswith("[") and s.endswith("]"):
        inner = s[1:-1].strip()
        return [] if not inner else [_scalar(p) for p in _split_inline_list(inner)]
    if len(s) >= 2 and s[0] == s[-1] and s[0] in ("'", '"'):
        if s[0] == '"':
            try:
                return json.loads(s)
            except json.JSONDecodeError:
                return s[1:-1]
        return s[1:-1].replace("''", "'")
    return s


def parse_simple_yaml(text: str) -> dict:
    """Parse the documented subset.  Raises ValueError on syntax we don't own."""
    data: dict = {}
    current_list = None
    current_item = None
    seen_keys = set()

    for lineno, raw in enumerate(text.splitlines(), 1):
        line = _strip_comment(raw)
        if not line.strip():
            continue
        expanded = line.expandtabs(2)
        indent = len(expanded) - len(expanded.lstrip(" "))
        body = expanded.strip()

        if indent == 0:
            if body.endswith(":") and ":" not in body[:-1]:
                key = body[:-1].strip()
                if key in seen_keys:
                    raise ValueError(f"linha {lineno}: chave duplicada {key!r}")
                seen_keys.add(key)
                data[key] = []
                current_list = data[key]
                current_item = None
                continue
            if ":" not in body:
                raise ValueError(f"linha {lineno}: esperado 'chave: valor'")
            key, _, val = body.partition(":")
            key = key.strip()
            if key in seen_keys:
                raise ValueError(f"linha {lineno}: chave duplicada {key!r}")
            seen_keys.add(key)
            data[key] = _scalar(val)
            current_list = None
            current_item = None
            continue

        if current_list is None:
            raise ValueError(f"linha {lineno}: indentação sem lista pai")

        if body.startswith("- "):
            body = body[2:].strip()
            if ":" not in body:
                current_item = {"__value__": _scalar(body)}
                current_list.append(current_item)
                continue
            key, _, val = body.partition(":")
            current_item = {key.strip(): _scalar(val)}
            current_list.append(current_item)
            continue

        if current_item is None or ":" not in body:
            raise ValueError(f"linha {lineno}: item de lista inválido")
        key, _, val = body.partition(":")
        key = key.strip()
        if key in current_item:
            raise ValueError(f"linha {lineno}: chave duplicada {key!r} no item")
        current_item[key] = _scalar(val)

    return data


def load_manifest(root: Path | None = None) -> dict:
    root = Path(root) if root else DEFAULT_ROOT
    path = root / MANIFEST_REL
    text = path.read_text(encoding="utf-8")
    force = os.environ.get("OMNIMIND_FORCE_FALLBACK_YAML") == "1"
    if not force:
        try:
            import yaml  # type: ignore

            data = yaml.safe_load(text)
        except ModuleNotFoundError:
            data = parse_simple_yaml(text)
    else:
        data = parse_simple_yaml(text)

    if not isinstance(data, dict) or not isinstance(data.get("crates"), list):
        raise ValueError(f"{path}: manifesto inválido (falta 'crates:')")
    for item in data["crates"]:
        if not isinstance(item, dict):
            raise ValueError(f"{path}: item de 'crates' não é mapa")
        missing = [f for f in REQUIRED_FIELDS if f not in item]
        if missing:
            raise ValueError(f"{path}: crate sem campos {missing}: {item.get('crate')}")
    # Expande ${VAR:-default} / ~ em runtime_root, db_path, metrics_path e
    # service_args antes de qualquer consumidor (list/get/validate/aggregate).
    return _expand_manifest_paths(data)


def crate_by_run_id(manifest: dict) -> dict:
    return {c["run_id"]: c for c in manifest["crates"] if c.get("run_id")}


def _fmt(value) -> str:
    if value is None:
        return ""
    if isinstance(value, bool):
        return "true" if value else "false"
    return str(value)


# ${VAR:-default} / ${VAR-default}, followed by ~ expansion.  The manifest is
# the single source of runtime paths, so every consumer (supervisor exec,
# validator, aggregate) must see the same expanded value instead of a literal
# `${OMNIMIND_RUN_ROOT:-~/...}` that a non-shell `exec` would not expand.
_ENV_REF_RE = re.compile(
    r"\$\{([A-Za-z_][A-Za-z0-9_]*)(?::-([^}]*)|-([^}]*))\}"
)


def expand_runtime_expr(raw: str) -> str:
    """Expand `${VAR:-default}` (and `${VAR-default}`) plus `~` in `raw`.

    An unset *or empty* variable falls back to the default when one is given;
    without a default it becomes the empty string.  The result is passed
    through ``os.path.expanduser`` so defaults such as
    ``${OMNIMIND_RUN_ROOT:-~/.local/share/omnimind/run}/gemelo`` resolve the
    `~` as well.  Non-strings are returned unchanged so callers can apply this
    to nullable manifest fields (``null`` for libraries/bindings).
    """
    if not isinstance(raw, str):
        return raw

    def _sub(match: re.Match[str]) -> str:
        name = match.group(1)
        default = match.group(2) if match.group(2) is not None else match.group(3)
        value = os.environ.get(name)
        if value is None or value == "":
            return "" if default is None else default
        return value

    return os.path.expanduser(_ENV_REF_RE.sub(_sub, raw))


def _expand_manifest_paths(manifest: dict) -> dict:
    """Return a copy of `manifest` with runtime paths/args expanded.

    Applied symmetrically to ``runtime_root``, ``metrics_aggregate`` and, per
    crate, ``db_path``, ``metrics_path`` and ``service_args``.  Lists are
    supported for ``service_args`` even though the current manifest uses a
    single string.
    """
    expanded = dict(manifest)
    for key in ("runtime_root", "metrics_aggregate"):
        if key in expanded:
            expanded[key] = expand_runtime_expr(expanded[key])

    crates = []
    for entry in manifest.get("crates", []):
        item = dict(entry)
        for key in ("db_path", "metrics_path"):
            value = item.get(key)
            if isinstance(value, str):
                item[key] = expand_runtime_expr(value)
        args = item.get("service_args")
        if isinstance(args, str):
            item["service_args"] = expand_runtime_expr(args)
        elif isinstance(args, list):
            item["service_args"] = [
                expand_runtime_expr(arg) if isinstance(arg, str) else arg for arg in args
            ]
        crates.append(item)
    expanded["crates"] = crates
    return expanded


def _fmt_tsv(value) -> str:
    """TSV cannot carry leading empty fields through bash `read` (tab is IFS
    whitespace), so null is encoded as '-' and decoded by the supervisor."""
    return "-" if value is None else _fmt(value)


# --------------------------------------------------------------------------
# Validation
# --------------------------------------------------------------------------
def _rel(path: Path, root: Path) -> str:
    try:
        return str(path.resolve().relative_to(root.resolve()))
    except ValueError:
        return str(path)


def validate(manifest: dict, root: Path) -> dict:
    errors: list[dict] = []
    warnings: list[dict] = []
    notes: list[dict] = []

    def add(bucket, code, crate, detail):
        bucket.append({"code": code, "crate": crate, "detail": detail})

    try:
        proc = subprocess.run(
            ["cargo", "metadata", "--no-deps", "--format-version", "1", "--manifest-path", str(root / "Cargo.toml")],
            cwd=root,
            capture_output=True,
            text=True,
            check=False,
        )
    except FileNotFoundError as exc:
        # `cargo` ausente do PATH: erro estruturado, sem traceback.
        add(errors, "cargo_metadata_failed", "-", f"cargo não encontrado: {exc}")
        return {"ok": False, "errors": errors, "warnings": warnings, "notes": notes,
                "workspace_members": 0, "manifest_crates": len(manifest["crates"]), "divergences": []}
    except OSError as exc:
        add(errors, "cargo_metadata_failed", "-", f"falha ao executar cargo: {exc}")
        return {"ok": False, "errors": errors, "warnings": warnings, "notes": notes,
                "workspace_members": 0, "manifest_crates": len(manifest["crates"]), "divergences": []}
    if proc.returncode != 0:
        add(errors, "cargo_metadata_failed", "-", (proc.stderr or proc.stdout).strip()[:800])
        return {"ok": False, "errors": errors, "warnings": warnings, "notes": notes,
                "workspace_members": 0, "manifest_crates": len(manifest["crates"]), "divergences": []}

    meta = json.loads(proc.stdout)
    members = {p["name"]: p for p in meta["packages"] if p["id"] in set(meta["workspace_members"])}
    entries = {c["crate"]: c for c in manifest["crates"]}
    run_root = Path(manifest.get("runtime_root") or DEFAULT_RUN_ROOT).expanduser()

    for name in sorted(set(members) - set(entries)):
        add(errors, "crate_missing_from_manifest", name, "package é workspace member mas não está no manifesto")
    for name in sorted(set(entries) - set(members)):
        add(errors, "crate_not_in_workspace", name, "manifesto lista crate que não é workspace member")

    seen_run_ids: dict[str, str] = {}
    seen_services: dict[str, str] = {}

    for name, entry in entries.items():
        pkg = members.get(name)
        if pkg is None:
            continue
        crate_dir = Path(pkg["manifest_path"]).parent
        declared_path = root / entry["path"]
        if crate_dir.resolve() != declared_path.resolve():
            add(errors, "path_mismatch", name,
                f"manifesto={entry['path']} cargo={_rel(crate_dir, root)}")

        if entry["kind"] not in VALID_KINDS:
            add(errors, "invalid_kind", name, entry["kind"])
        if entry["status"] not in VALID_STATUS:
            add(errors, "invalid_status", name, entry["status"])
        if entry["wave"] not in (1, 2):
            add(errors, "invalid_wave", name, str(entry["wave"]))
        if not entry["owner"]:
            add(errors, "missing_owner", name, "owner vazio")

        run_id = entry.get("run_id")
        service = entry.get("service")
        if run_id:
            if run_id in seen_run_ids:
                add(errors, "duplicate_run_id", name, f"run_id {run_id} também em {seen_run_ids[run_id]}")
            seen_run_ids[run_id] = name
        if service:
            if service in seen_services:
                add(errors, "duplicate_service", name, f"service {service} também em {seen_services[service]}")
            seen_services[service] = name
            expected_service = f"omnimind-{run_id}-service"
            if service != expected_service:
                add(warnings, "service_naming", name,
                    f"esperado {expected_service}, manifesto={service}")

        if entry["kind"] == "binding":
            if entry["status"] != "not_applicable":
                add(errors, "binding_must_be_not_applicable", name, entry["status"])
            if run_id or service:
                add(errors, "binding_has_service", name, "binding não deve ter run_id/service")
        elif entry["kind"] == "library" and entry["status"] == "not_applicable":
            # Biblioteca pura (ex.: codec OMNI3) não tem DB/métricas nem run_id.
            if run_id or service:
                add(errors, "non_service_has_service", name, "biblioteca pura não deve ter run_id/service")
        else:
            if not run_id or not service:
                add(errors, "service_missing_identity", name, "crate de serviço sem run_id/service")
            db_path = entry.get("db_path")
            metrics_path = entry.get("metrics_path")
            if not db_path or not metrics_path:
                add(errors, "missing_observability_paths", name, "db_path/metrics_path ausentes")
            if db_path:
                want_dir = run_root / str(run_id)
                if Path(db_path).parent != want_dir:
                    add(errors, "db_path_outside_run_dir", name, f"{db_path} != {want_dir}/...")
                if Path(db_path).name != "state.sqlite":
                    add(warnings, "db_filename_contract", name,
                        f"contrato pede state.sqlite; manifesto usa {Path(db_path).name}")
            if metrics_path:
                want = run_root / str(run_id) / "metrics.json"
                if Path(metrics_path) != want:
                    add(errors, "metrics_path_mismatch", name, f"{metrics_path} != {want}")
            if entry.get("db_engine") != "sqlite":
                add(errors, "db_engine_not_sqlite", name, str(entry.get("db_engine")))
            if entry.get("db_wal") is not True:
                add(errors, "db_wal_disabled", name, "contrato exige WAL")
            if entry.get("metrics_schema") != "omnimind-runtime-metrics/v1":
                add(errors, "metrics_schema_mismatch", name, str(entry.get("metrics_schema")))

        targets = pkg.get("targets", [])
        bins = {t["name"] for t in targets if "bin" in t.get("kind", [])}
        cdylibs = {t["name"] for t in targets if "cdylib" in t.get("kind", [])}
        expected_bin = entry.get("binary")
        source_path = root / str(entry.get("binary_source") or "")
        source_exists = source_path.is_file()
        bin_present = expected_bin in bins if expected_bin else False

        if entry["kind"] == "binding":
            if expected_bin not in cdylibs:
                add(errors, "cdylib_target_missing", name, f"target cdylib {expected_bin} ausente no cargo metadata")
        elif entry["kind"] == "library" and entry["status"] == "not_applicable":
            # Biblioteca pura: sem target binário/cdylib obrigatório.
            pass
        elif entry["status"] == "present":
            if not bin_present:
                add(errors, "status_present_without_bin_target", name,
                    f"status=present mas cargo metadata não tem bin {expected_bin}")
            if not source_exists:
                add(errors, "status_present_without_source", name, f"arquivo ausente: {entry['binary_source']}")
            if source_exists:
                body = source_path.read_text(encoding="utf-8", errors="replace")
                for flag in ("--status", "--once"):
                    if flag in body:
                        continue
                    # O binário pode ser um alias fino; o contrato pode estar
                    # implementado no módulo do crate (ex.: kernel engines).
                    found_in_crate = False
                    for rs in crate_dir.rglob("*.rs"):
                        try:
                            if flag in rs.read_text(encoding="utf-8", errors="replace"):
                                found_in_crate = True
                                break
                        except OSError:
                            continue
                    if not found_in_crate:
                        add(warnings, "service_cli_flag_missing", name,
                            f"{entry['binary_source']} e demais fontes do crate não mencionam {flag} (contrato de runtime)")
            if expected_bin not in bins:
                add(warnings, "declared_binary_not_built_target", name, str(expected_bin))
        elif entry["status"] == "absent":
            if bin_present:
                add(errors, "status_absent_but_bin_target_exists", name,
                    f"cargo metadata tem bin {expected_bin}; atualize o manifesto")
            if source_exists:
                add(errors, "status_absent_but_source_exists", name,
                    f"arquivo existe: {entry['binary_source']}; atualize o manifesto")

        for aux in entry.get("aux_binaries") or []:
            if aux not in bins:
                add(warnings, "aux_binary_target_missing", name, f"auxiliar declarado inexistente: {aux}")

        if entry["wave"] == 1 and entry["owner"] not in {"agent-A", "agent-B", "agent-C", "agent-D", "agent-G"}:
            add(warnings, "wave1_owner_unexpected", name, entry["owner"])

    notes.append({"code": "workspace_count", "crate": "-", "detail": f"{len(members)} workspace members"})
    notes.append({"code": "manifest_count", "crate": "-", "detail": f"{len(entries)} entradas no manifesto"})
    notes.append({"code": "status_present", "crate": "-",
                  "detail": ", ".join(sorted(n for n, e in entries.items() if e["status"] == "present")) or "(nenhum)"})
    notes.append({"code": "status_absent_count", "crate": "-",
                  "detail": str(sum(1 for e in entries.values() if e["status"] == "absent"))})
    notes.append({"code": "status_not_applicable", "crate": "-",
                  "detail": ", ".join(sorted(n for n, e in entries.items() if e["status"] == "not_applicable")) or "(nenhum)"})
    notes.append({"code": "cargo_metadata", "crate": "-", "detail": f"exit={proc.returncode}, {len(meta['packages'])} packages"})

    divergences = [d for d in (errors + warnings) if d["code"] not in {"workspace_count"}]
    return {
        "ok": not errors,
        "generated_at": datetime.now(timezone.utc).isoformat(),
        "workspace_members": len(members),
        "manifest_crates": len(entries),
        "errors": errors,
        "warnings": warnings,
        "notes": notes,
        "divergences": divergences,
    }


# --------------------------------------------------------------------------
# CLI
# --------------------------------------------------------------------------
def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Manifest reader/validator do runtime omnimind")
    parser.add_argument("--root", default=str(DEFAULT_ROOT), help="raiz do workspace")
    sub = parser.add_subparsers(dest="cmd", required=True)

    p_list = sub.add_parser("list", help="lista crates do manifesto")
    p_list.add_argument("--json", action="store_true")
    p_list.add_argument("--runnable", action="store_true",
                        help="somente entradas com run_id (serviços/bindings operáveis)")

    p_get = sub.add_parser("get", help="imprime um campo de um run_id")
    p_get.add_argument("run_id")
    p_get.add_argument("field")

    p_val = sub.add_parser("validate", help="cruza manifesto com cargo metadata")
    p_val.add_argument("--json", action="store_true")
    p_val.add_argument("--strict", action="store_true", help="warnings também falham")

    args = parser.parse_args(argv)
    root = Path(args.root).resolve()

    try:
        manifest = load_manifest(root)
    except (OSError, ValueError) as exc:
        print(f"erro: {exc}", file=sys.stderr)
        return 2

    if args.cmd == "list":
        entries = [c for c in manifest["crates"] if c.get("run_id") or not args.runnable]
        if args.json:
            print(json.dumps(entries, ensure_ascii=False, indent=2))
            return 0
        for c in entries:
            print("\t".join(_fmt_tsv(c.get(k)) for k in (
                "run_id", "crate", "service", "kind", "status", "binary",
                "binary_source", "db_path", "metrics_path", "service_args")))
        return 0

    if args.cmd == "get":
        entry = crate_by_run_id(manifest).get(args.run_id)
        if entry is None:
            print(f"run_id desconhecido: {args.run_id}", file=sys.stderr)
            return 1
        if args.field not in entry:
            print(f"campo desconhecido: {args.field}", file=sys.stderr)
            return 1
        print(_fmt(entry[args.field]))
        return 0

    if args.cmd == "validate":
        result = validate(manifest, root)
        if args.json:
            print(json.dumps(result, ensure_ascii=False, indent=2))
        else:
            print(f"workspace members: {result['workspace_members']} | manifesto: {result['manifest_crates']}")
            for n in result["notes"]:
                print(f"  note  [{n['code']}] {n['detail']}")
            for d in result["errors"]:
                print(f"  ERROR [{d['code']}] {d['crate']}: {d['detail']}")
            for d in result["warnings"]:
                print(f"  WARN  [{d['code']}] {d['crate']}: {d['detail']}")
            verdict = "OK" if result["ok"] else "FAIL"
            print(f"verdict: {verdict} | errors={len(result['errors'])} warnings={len(result['warnings'])}")
        if not result["ok"]:
            return 1
        if args.strict and result["warnings"]:
            return 1
        return 0

    return 2


if __name__ == "__main__":
    sys.exit(main())
