#!/usr/bin/env python3
"""Inventory the live src/ and scripts/ tree without modifying it.

Outputs a CSV/JSON inventory with extension, size, marker hits, whether a
DIRECTORY_CONTRACT.yaml exists near the file, and a suggested classification.
The suggested classification is a proposal for review, not an automatic rewrite.
"""

from __future__ import annotations

import argparse
import csv
import json
import re
import sys
from pathlib import Path

MARKERS = {
    "deprecated": re.compile(r"\bdeprecated\b", re.IGNORECASE),
    "pending": re.compile(r"\bpending\b", re.IGNORECASE),
    "stub": re.compile(r"\bstub\b", re.IGNORECASE),
    "redirect": re.compile(r"\bredirect(?:s|ed)?\b", re.IGNORECASE),
    "remendo": re.compile(r"\bremendo\b", re.IGNORECASE),
    "todo": re.compile(r"\bTODO\b", re.IGNORECASE),
    "fixme": re.compile(r"\bFIXME\b", re.IGNORECASE),
}

TYPE_ORDER = [
    "deprecated",
    "historical_stub_or_shim",
    "stub",
    "shim",
    "redirect",
    "superseded",
    "compatibility",
    "legacy",
    "_recuperado",
    "_recuperada",
    "non_python_or_empty",
    "autopoietic_repair",
]


def read_text(path: Path, limit: int = 2_000_000) -> str:
    try:
        return path.read_text(encoding="utf-8", errors="replace")[:limit]
    except OSError:
        return ""


def marker_hits(text: str) -> dict[str, bool]:
    return {name: bool(pattern.search(text)) for name, pattern in MARKERS.items()}


def contract_near(path: Path) -> Path | None:
    """Find the nearest DIRECTORY_CONTRACT.yaml in the same/parent dirs."""
    for parent in [path.parent, *path.parents]:
        candidate = parent / "DIRECTORY_CONTRACT.yaml"
        if candidate.is_file():
            return candidate
    return None


def suggested(row: dict) -> str:
    types = row["contract_types"]
    if "autopoietic_repair" in types or row["marker_remendo"]:
        return "patch_ledger_fixtures"
    if any(
        t in types
        for t in (
            "deprecated",
            "historical_stub_or_shim",
            "stub",
            "shim",
            "redirect",
            "superseded",
            "compatibility",
            "legacy",
            "_recuperado",
            "_recuperada",
            "non_python_or_empty",
        )
    ):
        return "archive_redirect_verify"
    if "pending" in types or row["marker_pending"]:
        return "contract_fixture"
    if row["marker_deprecated"]:
        return "archive_redirect_verify"
    return "integration_reference_parity"


def contract_types(contract: Path | None, rel: str) -> list[str]:
    if contract is None:
        return []
    text = read_text(contract, 5_000_000)
    # Keep this deliberately simple: the full YAML is rich; the inventory flags
    # whether a module is named in the contract and the nearby type keywords.
    if rel not in text:
        return []
    window = text[text.find(rel) : text.find(rel) + 4_000]
    return [
        t
        for t in TYPE_ORDER
        if re.search(rf"\b{re.escape(t)}\b", window, re.IGNORECASE)
    ]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", default="/content/omnimind-kilombo-sovereign-live")
    parser.add_argument("--out", default="/tmp/omnimind/python_inventory.csv")
    parser.add_argument("--json", default="/tmp/omnimind/python_inventory.json")
    parser.add_argument("--dirs", nargs="+", default=["src", "scripts"])
    args = parser.parse_args()

    root = Path(args.root).resolve()
    rows: list[dict] = []
    for directory in args.dirs:
        base = root / directory
        if not base.exists():
            continue
        for path in base.rglob("*"):
            if not path.is_file():
                continue
            try:
                rel = path.relative_to(root).as_posix()
            except ValueError:
                continue
            text = read_text(path)
            hits = marker_hits(text)
            contract = contract_near(path)
            rows.append(
                {
                    "path": rel,
                    "ext": path.suffix.lstrip(".") or "",
                    "lines": len(text.splitlines()),
                    "bytes": path.stat().st_size,
                    "marker_deprecated": hits["deprecated"],
                    "marker_pending": hits["pending"],
                    "marker_stub": hits["stub"],
                    "marker_redirect": hits["redirect"],
                    "marker_remendo": hits["remendo"],
                    "marker_todo": hits["todo"],
                    "marker_fixme": hits["fixme"],
                    "contract": contract.name if contract else "",
                    "contract_types": ";".join(contract_types(contract, rel)),
                    "suggested": "",
                }
            )

    for row in rows:
        row["suggested"] = suggested(row)

    out_csv = Path(args.out)
    out_csv.parent.mkdir(parents=True, exist_ok=True)
    fieldnames = [
        "path",
        "ext",
        "lines",
        "bytes",
        "marker_deprecated",
        "marker_pending",
        "marker_stub",
        "marker_redirect",
        "marker_remendo",
        "marker_todo",
        "marker_fixme",
        "contract",
        "contract_types",
        "suggested",
    ]
    with out_csv.open("w", newline="", encoding="utf-8") as fh:
        writer = csv.DictWriter(fh, fieldnames=fieldnames)
        writer.writeheader()
        writer.writerows(rows)

    summary = {
        "root": str(root),
        "dirs": args.dirs,
        "files": len(rows),
        "py": sum(r["ext"] == "py" for r in rows),
        "sh": sum(r["ext"] == "sh" for r in rows),
        "rs": sum(r["ext"] == "rs" for r in rows),
        "with_contract": sum(bool(r["contract"]) for r in rows),
        "suggested_counts": {},
    }
    for row in rows:
        summary["suggested_counts"][row["suggested"]] = (
            summary["suggested_counts"].get(row["suggested"], 0) + 1
        )
    out_json = Path(args.json)
    out_json.parent.mkdir(parents=True, exist_ok=True)
    out_json.write_text(
        json.dumps(summary, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )

    print(json.dumps(summary, ensure_ascii=False, indent=2))
    print(f"csv={out_csv} json={out_json}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
