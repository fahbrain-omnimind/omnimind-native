#!/usr/bin/env python3
"""Read-only operations audit for OmniMind activities, tickets and work folders.

This is the agent-facing front end for the "auditar bancos, tickets, ciclos e
pastas de trabalho" workflow. It:

- runs the existing read-only Erika activity/readiness audit (SQLite mode=ro,
  no persisting /machine/ternary, no writes);
- inventories pending/reconciliation/operator/cycle/evaluation reports;
- counts board markers in PENDENCIAS_ATIVAS/CONSOLIDADAS;
- scans configurable work folders for file metadata and classifies them
  (ticket, evaluation, cycle, backup, data, code, doc);
- extracts candidate next actions from the reports.

It never writes to the audited databases or work folders. Reports are written
0600 under an output directory (default: the Hermes temp root). Exit codes:
0 = report generated (degraded is a finding, not a failure unless --strict),
1 = required audit/read error, 2 = usage/IO error.
"""
from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
SCRIPT_DIR = Path(__file__).resolve().parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

from path_safety import temp_root  # noqa: E402

DEFAULT_KILOMBO = Path(os.environ.get("OMNI_KILOMBO_ROOT", "/content/omnimind-kilombo-sovereign-live"))
DEFAULT_OMNI_WORKER = Path(os.environ.get("OMNI_OMNI_WORKER_ROOT", "/content/omni_worker"))
DEFAULT_WORK_ROOTS = [
    ROOT / "data/monitor",
    DEFAULT_OMNI_WORKER / "data/app_delivery_workspace",
    DEFAULT_OMNI_WORKER / "docs/audit",
    DEFAULT_KILOMBO / "docs/reports_runtime",
    DEFAULT_KILOMBO / "docs/implementation/pending",
    DEFAULT_KILOMBO / "runtime_config",
    Path(
        "/content/drive/.shortcut-targets-by-id/"
        "1_R69tYX36JUDRnUDCDkqTZEnXXbD-Q78/omni_worker_backups"
    ),
]
REPORT_RE = re.compile(
    r"(pending|ticket|eval|cycle|activity|reconcil|operator_audit|audit).*\.(md|json|jsonl|txt)$",
    re.I,
)
BOARD_MARKERS = (
    "pending_sync_to_consolidadas",
    "pending_sync_to_ativas",
    "open_markers",
    "done_markers",
)
SKIP_DIRS = {
    ".git",
    ".hg",
    ".svn",
    "node_modules",
    "__pycache__",
    ".venv",
    "venv",
    "site-packages",
    "build",
    "dist",
    ".mypy_cache",
    ".pytest_cache",
    ".ruff_cache",
}
MAX_TEXT_BYTES = 5_000_000


def _now() -> str:
    return datetime.now(UTC).isoformat(timespec="seconds")


def _iso(ts: float) -> str:
    return datetime.fromtimestamp(ts, UTC).isoformat(timespec="seconds")


def _write_private(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
    fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, "w", encoding="utf-8") as f:
        f.write(text)
    path.chmod(0o600)


def _iter_files(roots: list[Path], max_files: int):
    seen = 0
    for root in roots:
        root = Path(root)
        if not root.exists():
            continue
        for dirpath, dirnames, filenames in os.walk(root):
            dirnames[:] = sorted(d for d in dirnames if d not in SKIP_DIRS)
            for name in sorted(filenames):
                path = Path(dirpath) / name
                if path.is_symlink():
                    continue
                try:
                    st = path.stat()
                except OSError:
                    continue
                yield path, st
                seen += 1
                if seen >= max_files:
                    return


def classify(path: Path) -> str:
    name = path.name.lower()
    if any(k in name for k in ("ticket", "task", "pending", "backlog", "issue", "queue")):
        return "ticket"
    if any(k in name for k in ("eval", "audit", "review", "validation", "reconcil")):
        return "evaluation"
    if any(k in name for k in ("cycle", "phase", "run", "sync", "monitor")):
        return "cycle"
    if any(k in name for k in ("backup", "manifest", "sha256", ".tar.", ".tgz", ".zip", ".gz")):
        return "backup"
    if any(k in name for k in (".parquet", ".npy", ".npz", ".jsonl", ".sqlite", ".db", ".faiss")):
        return "data"
    if path.suffix.lower() in {".py", ".rs", ".js", ".ts", ".sh", ".yaml", ".yml", ".toml", ".cargo"}:
        return "code"
    if path.suffix.lower() in {".md", ".txt", ".pdf"}:
        return "doc"
    return "other"


def scan_work_folders(roots: list[Path], max_files: int = 2000) -> dict[str, Any]:
    items: list[dict[str, Any]] = []
    by_root: dict[str, dict[str, int]] = {}
    by_category: dict[str, int] = {}
    total_bytes = 0
    newest: tuple[float, str] | None = None
    oldest: tuple[float, str] | None = None
    truncated = False
    for root in roots:
        root = Path(root)
        if not root.exists():
            continue
        count = 0
        for path, st in _iter_files([root], max_files):
            rel = path.relative_to(root) if path.is_relative_to(root) else path
            category = classify(path)
            item = {
                "path": str(path),
                "root": str(root),
                "relative": str(rel),
                "size": st.st_size,
                "mtime": _iso(st.st_mtime),
                "category": category,
                "ext": path.suffix.lower(),
            }
            items.append(item)
            by_root[root.name] = by_root.get(root.name, 0) + 1
            by_category[category] = by_category.get(category, 0) + 1
            total_bytes += st.st_size
            if newest is None or st.st_mtime > newest[0]:
                newest = (st.st_mtime, str(path))
            if oldest is None or st.st_mtime < oldest[0]:
                oldest = (st.st_mtime, str(path))
            count += 1
        if count >= max_files:
            truncated = True
    return {
        "roots": [str(r) for r in roots],
        "files": len(items),
        "bytes": total_bytes,
        "by_root": by_root,
        "by_category": by_category,
        "newest": {"mtime": _iso(newest[0]), "path": newest[1]} if newest else None,
        "oldest": {"mtime": _iso(oldest[0]), "path": oldest[1]} if oldest else None,
        "truncated": truncated,
        "items": items,
    }


def _action_from_item(item: Any, key: str) -> dict[str, Any] | None:
    if isinstance(item, str):
        return {
            "priority": "P0" if key == "p0_recommended_next" else "P1",
            "title": item[:500],
            "detail": key,
            "kind": key,
        }
    if not isinstance(item, dict):
        return None
    title = (
        item.get("task")
        or item.get("name")
        or item.get("lane")
        or item.get("id")
        or item.get("action")
        or "sem-titulo"
    )
    priority = str(item.get("priority") or ("P0" if key == "p0_recommended_next" else "P1"))
    detail = item.get("why") or item.get("reading") or item.get("evidence") or ""
    return {
        "priority": priority,
        "title": str(title)[:500],
        "detail": str(detail)[:2000],
        "kind": key,
    }


def _json_signals(data: Any) -> tuple[list[str], dict[str, Any], list[dict[str, Any]]]:
    signals: list[str] = []
    summary: dict[str, Any] = {}
    actions: list[dict[str, Any]] = []
    if not isinstance(data, dict):
        return ["not-json-object"], summary, actions
    summary = {k: data[k] for k in ("status", "phase", "mode") if k in data}
    for key in ("before", "after"):
        if key not in data:
            continue
        value = data[key]
        if isinstance(value, dict):
            compact = {
                k: value[k]
                for k in (
                    "pending_count",
                    "completed_count",
                    "tasks_count",
                    "in_progress_count",
                    "open_markers",
                    "done_markers",
                )
                if k in value
            }
            rendered = json.dumps(compact, ensure_ascii=False) if compact else json.dumps(value, ensure_ascii=False)
        else:
            rendered = json.dumps(value, ensure_ascii=False)
        signals.append(f"{key}: {rendered[:500]}")
    for key in ("p0_recommended_next", "still_open_or_current", "stale_or_reclassify", "phase56_failed_actions"):
        if key in data:
            signals.append(f"{key}: {len(data[key] or [])}")
    if "moved_to_completed_count" in data:
        signals.append(f"moved_to_completed_count: {data['moved_to_completed_count']}")
    if "moved_by_reason_counter" in data:
        signals.append(
            f"moved_by_reason_counter: {json.dumps(data['moved_by_reason_counter'], ensure_ascii=False)[:500]}"
        )
    for key in ("p0_recommended_next", "still_open_or_current", "stale_or_reclassify"):
        for item in (data.get(key) or [])[:30]:
            action = _action_from_item(item, key)
            if action:
                actions.append(action)
    if "moved_to_completed_count" in data:
        actions.append(
            {
                "priority": "P1",
                "title": f"Reconcile {data['moved_to_completed_count']} tasks moved to completed",
                "detail": json.dumps(data.get("moved_by_reason_counter", {}), ensure_ascii=False)[:1000],
                "kind": "reconciliation",
            }
        )
    seen: set[tuple[str, str, str]] = set()
    unique: list[dict[str, Any]] = []
    for action in actions:
        key = (action["priority"], action["title"], action["kind"])
        if key not in seen:
            seen.add(key)
            unique.append(action)
    return signals[:30], summary, unique[:200]


def _md_signals(text: str) -> list[str]:
    out: list[str] = []
    patterns = (
        r"P[0-3]\b",
        r"\bpending\b",
        r"\bopen\b",
        r"\bin_progress\b",
        r"\bstill open\b",
        r"\bstale\b",
        r"\bforced_manual_user_confirmation\b",
        r"\bboard marker",
        r"\bpending_sync_to_",
    )
    for line in text.splitlines():
        low = line.lower()
        if any(re.search(p, low) for p in patterns):
            stripped = line.strip()
            if stripped and stripped not in out:
                out.append(stripped[:1000])
        if len(out) >= 120:
            break
    return out


def scan_reports(
    roots: list[Path], max_files_per_root: int = 5000, max_reports: int = 1000
) -> list[dict[str, Any]]:
    reports: list[dict[str, Any]] = []
    for root in roots:
        root = Path(root)
        if not root.exists():
            continue
        for path, st in _iter_files([root], max_files_per_root):
            if not REPORT_RE.search(path.name):
                continue
            if st.st_size > MAX_TEXT_BYTES:
                reports.append(
                    {
                        "path": str(path),
                        "size": st.st_size,
                        "mtime": _iso(st.st_mtime),
                        "skipped_reason": "too_large",
                    }
                )
                continue
            try:
                text = path.read_text(encoding="utf-8", errors="replace")
            except OSError as exc:
                reports.append({"path": str(path), "size": st.st_size, "error": type(exc).__name__})
                continue
            item: dict[str, Any] = {
                "path": str(path),
                "root": str(root),
                "size": st.st_size,
                "mtime": _iso(st.st_mtime),
                "extension": path.suffix.lower(),
            }
            if path.suffix.lower() == ".json":
                try:
                    data = json.loads(text)
                except json.JSONDecodeError as exc:
                    item["error"] = f"json_decode: {exc}"
                    item["signals"] = _md_signals(text)
                else:
                    item["signals"], item["summary"], item["actions"] = _json_signals(data)
            else:
                item["signals"] = _md_signals(text)
            reports.append(item)
            if len(reports) >= max_reports:
                return reports
    return reports


def count_board_markers(roots: list[Path], max_files_per_root: int = 5000) -> dict[str, Any]:
    files: list[dict[str, Any]] = []
    totals = {m: 0 for m in BOARD_MARKERS}
    totals["TODO"] = 0
    totals["PENDEN"] = 0
    totals["unchecked_boxes"] = 0
    for root in roots:
        root = Path(root)
        if not root.exists():
            continue
        for path, st in _iter_files([root], max_files_per_root):
            if not path.name.upper().startswith("PENDENCIAS"):
                continue
            try:
                text = path.read_text(encoding="utf-8", errors="replace")
            except OSError:
                continue
            counts = {m: len(re.findall(re.escape(m), text, re.I)) for m in BOARD_MARKERS}
            counts["TODO"] = len(re.findall(r"\bTODO\b", text, re.I))
            counts["PENDEN"] = len(re.findall(r"PENDEN", text, re.I))
            counts["unchecked_boxes"] = len(re.findall(r"^\s*[-*]\s*\[ \]", text, re.M))
            for key in totals:
                totals[key] += counts.get(key, 0)
            files.append(
                {
                    "path": str(path),
                    "size": st.st_size,
                    "mtime": _iso(st.st_mtime),
                    "counts": counts,
                }
            )
    return {"files": files, "totals": totals}


def extract_next_actions(reports: list[dict[str, Any]]) -> list[dict[str, Any]]:
    actions: list[dict[str, Any]] = []

    def add(source: str, priority: str, title: str, detail: str = "", kind: str = "action") -> None:
        actions.append(
            {
                "source": source,
                "priority": priority,
                "title": title[:500],
                "detail": detail[:2000],
                "kind": kind,
            }
        )

    for report in reports:
        path = report.get("path", "")
        for action in report.get("actions") or []:
            add(
                path,
                action.get("priority", "P1"),
                action.get("title", ""),
                action.get("detail", ""),
                action.get("kind", "action"),
            )
        for signal in report.get("signals") or []:
            if signal.startswith("#"):
                continue
            if signal.startswith(
                (
                    "status:",
                    "phase:",
                    "mode:",
                    "before:",
                    "after:",
                    "p0_recommended_next:",
                    "still_open_or_current:",
                    "stale_or_reclassify:",
                    "moved_to_completed_count:",
                    "moved_by_reason_counter:",
                )
            ):
                continue
            if re.search(r"P[0-3]\b", signal, re.I) or re.search(r"\bstill open\b", signal, re.I):
                add(path, "P1", signal[:500], "", "report-signal")
    # stable, deduplicated order
    seen: set[tuple[str, str, str]] = set()
    out = []
    for action in actions:
        key = (action["source"], action["priority"], action["title"])
        if key in seen:
            continue
        seen.add(key)
        out.append(action)
    return out


def _render_md(report: dict[str, Any]) -> str:
    lines = [
        f"# Operações/ativo audit — {report['generated_at']}",
        "",
        f"- status: **{report['status']}**",
        f"- ok: {str(report['ok']).lower()}",
        f"- activity readiness: {report['activity'].get('readiness', 'n/a')}",
        f"- activity reasons: {', '.join(report['activity'].get('reasons', [])) or '—'}",
        f"- activity warnings: {', '.join(report['activity'].get('warnings', [])) or '—'}",
        f"- work files: {report['work_folders']['files']}",
        f"- pending reports inventoried: {len(report['pending_reports'])}",
        f"- next actions: {len(report['next_actions'])}",
        "",
        "## Activity",
    ]
    activity = report["activity"]
    if activity.get("error"):
        lines.append(f"- erro: {activity['error']}")
    else:
        lines.append(f"- exit: {activity.get('exit_code')}")
        lines.append(f"- report: `{activity.get('report', 'n/a')}`")
        lines.append(f"- banks: {json.dumps(activity.get('banks', {}), ensure_ascii=False)[:1500]}")
        lines.append(f"- side effects unchanged: {activity.get('side_effects', {}).get('unchanged', 'n/a')}")
    lines.extend(["", "## Pending reports", ""])
    if report["pending_reports"]:
        lines.append("| path | size | signals |")
        lines.append("|---|---:|---|")
        for item in report["pending_reports"][:80]:
            sig = "; ".join(item.get("signals", [])[:3])[:500].replace("|", "\\|")
            lines.append(f"| `{item.get('path')}` | {item.get('size')} | {sig} |")
    else:
        lines.append("nenhum relatório encontrado nos roots configurados.")
    lines.extend(["", "## Board markers", ""])
    lines.append(f"totals: `{json.dumps(report['board_markers']['totals'], ensure_ascii=False)}`")
    lines.extend(["", "## Work folders", ""])
    wf = report["work_folders"]
    lines.append(f"roots: {', '.join(f'`{r}`' for r in wf['roots'])}")
    lines.append(f"files: {wf['files']} — bytes: {wf['bytes']} — truncated: {wf['truncated']}")
    lines.append(f"by_root: `{json.dumps(wf['by_root'], ensure_ascii=False)}`")
    lines.append(f"by_category: `{json.dumps(wf['by_category'], ensure_ascii=False)}`")
    lines.extend(["", "## Next actions", ""])
    if report["next_actions"]:
        for action in report["next_actions"][:120]:
            lines.append(
                f"- [{action['priority']}] **{action['title']}** "
                f"({action['kind']}) — `{action['source']}`"
            )
            if action.get("detail"):
                lines.append(f"  - {action['detail'][:1000]}")
    else:
        lines.append("nenhuma ação candidata extraída.")
    lines.extend(["", "## Limites", ""])
    for limit in report["limitations"]:
        lines.append(f"- {limit}")
    lines.append("")
    return "\n".join(lines)


def build_report(
    *,
    activity: dict[str, Any] | None,
    pending_reports: list[dict[str, Any]],
    board_markers: dict[str, Any],
    work_folders: dict[str, Any],
    next_actions: list[dict[str, Any]],
    missing_roots: list[str],
    limitations: list[str],
) -> dict[str, Any]:
    if activity is None:
        status = "ok"
        ok = True
    elif activity.get("error"):
        status = "error"
        ok = False
    elif activity.get("readiness") in {"ready", "standby"}:
        status = "ok"
        ok = True
    else:
        status = "degraded"
        ok = True
    return {
        "schema": "omnimind-ops-audit-v1",
        "generated_at": _now(),
        "status": status,
        "ok": ok,
        "activity": activity or {"error": "activity audit disabled", "readiness": "n/a"},
        "pending_reports": pending_reports,
        "board_markers": board_markers,
        "work_folders": work_folders,
        "next_actions": next_actions,
        "missing_roots": missing_roots,
        "limitations": limitations,
    }


def _default_roots(args: argparse.Namespace) -> list[Path]:
    if args.work_roots:
        return [Path(p) for p in args.work_roots]
    roots = list(DEFAULT_WORK_ROOTS)
    if args.kilombo_root:
        roots.append(Path(args.kilombo_root) / "docs/reports_runtime")
        roots.append(Path(args.kilombo_root) / "docs/implementation/pending")
        roots.append(Path(args.kilombo_root) / "runtime_config")
    if args.omni_worker_root:
        roots.append(Path(args.omni_worker_root) / "data/app_delivery_workspace")
        roots.append(Path(args.omni_worker_root) / "docs/audit")
    # de-duplicate while preserving order
    out: list[Path] = []
    seen: set[str] = set()
    for root in roots:
        key = str(root.resolve()) if root.exists() else str(root)
        if key not in seen:
            seen.add(key)
            out.append(root)
    return out


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--kilombo-root", type=Path, default=None)
    parser.add_argument("--omni-worker-root", type=Path, default=None)
    parser.add_argument(
        "--work-roots",
        action="append",
        default=None,
        help="comma-separated work roots; repeatable; overrides defaults",
    )
    parser.add_argument("--out-dir", type=Path, default=None)
    parser.add_argument("--max-files", type=int, default=2000)
    parser.add_argument("--no-activity", action="store_true")
    parser.add_argument("--strict", action="store_true")
    args = parser.parse_args(argv)

    roots = _default_roots(args)
    if args.work_roots:
        roots = [Path(p) for chunk in args.work_roots for p in chunk.split(",") if p.strip()]
    out_dir = args.out_dir or (temp_root() / "ops_audits")
    out_dir.mkdir(parents=True, exist_ok=True, mode=0o700)

    missing = [str(r) for r in roots if not r.exists()]
    limitations = [
        "Snapshot point-in-time; contagens e relatórios mudam.",
        "A varredura é metadados; não lê o conteúdo de PDFs/binários grandes.",
        "A heurística de classificação por nome pode errar casos mistos.",
        "Relatórios JSON/MD são interpretados, não executados; nada é corrigido automaticamente.",
        "Este audit não escreve nos bancos de trabalho nem nos bancos Erika; só escreve o relatório 0600.",
    ]
    if missing:
        limitations.append("Roots ausentes: " + ", ".join(missing))

    activity = None
    if not args.no_activity:
        activity = _run_activity_audit(out_dir / "activity")

    pending = scan_reports(roots, max_files_per_root=5000, max_reports=1000)
    board = count_board_markers(roots)
    work = scan_work_folders(roots, max_files=args.max_files)
    actions = extract_next_actions(pending)
    report = build_report(
        activity=activity,
        pending_reports=pending,
        board_markers=board,
        work_folders=work,
        next_actions=actions,
        missing_roots=missing,
        limitations=limitations,
    )

    json_path = out_dir / f"audit_ops_{datetime.now(UTC).strftime('%Y%m%dT%H%M%SZ')}.json"
    md_path = out_dir / f"audit_ops_{datetime.now(UTC).strftime('%Y%m%dT%H%M%SZ')}.md"
    _write_private(json_path, json.dumps(report, ensure_ascii=False, indent=2))
    _write_private(md_path, _render_md(report))

    print(f"report: {json_path}")
    print(f"markdown: {md_path}")
    print(f"status: {report['status']} — activity: {report['activity'].get('readiness', 'n/a')}")
    print(f"work files: {work['files']} — pending reports: {len(pending)} — next actions: {len(actions)}")
    if missing:
        print(f"missing roots: {len(missing)}")

    if activity is not None and activity.get("error"):
        return 1
    if args.strict and report["status"] != "ok":
        return 1
    return 0


def _run_activity_audit(out_dir: Path) -> dict[str, Any]:
    script = ROOT / "scripts" / "audit_activity_readiness.py"
    if not script.exists():
        return {"error": f"audit_activity_readiness.py not found: {script}", "readiness": "error"}
    out_dir.mkdir(parents=True, exist_ok=True, mode=0o700)
    cmd = [sys.executable, str(script), "--no-http", "--out-dir", str(out_dir)]
    try:
        proc = subprocess.run(cmd, capture_output=True, text=True, timeout=180, check=False)
    except subprocess.TimeoutExpired:
        return {"error": "activity audit timed out", "readiness": "error"}
    jsons = sorted(out_dir.glob("erika_activity_*.json"), key=lambda p: p.stat().st_mtime, reverse=True)
    if not jsons:
        return {
            "error": "activity audit produced no JSON",
            "exit_code": proc.returncode,
            "stdout_tail": proc.stdout[-2000:],
            "stderr_tail": proc.stderr[-2000:],
            "readiness": "error",
        }
    try:
        data = json.loads(jsons[0].read_text(encoding="utf-8"))
    except Exception as exc:
        return {"error": f"cannot parse activity JSON: {exc}", "readiness": "error"}
    return {
        "ok": bool(data.get("ok")),
        "readiness": data.get("readiness"),
        "reasons": data.get("reasons", []),
        "warnings": data.get("warnings", []),
        "exit_code": proc.returncode,
        "report": str(jsons[0]),
        "banks": data.get("banks", {}),
        "machine_last": data.get("machine_last"),
        "activations": data.get("activations"),
        "steer": data.get("steer"),
        "side_effects": data.get("side_effects"),
    }


if __name__ == "__main__":
    raise SystemExit(main())
