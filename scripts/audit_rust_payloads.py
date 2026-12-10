#!/usr/bin/env python3
"""Read-only sanity scan for JSON/CSV payloads produced by Rust/tools.

This is not a schema/profile audit. It reports empty containers, empty
strings, and zero numeric candidates so a human can decide whether the zero
is valid (e.g. a metric that was not measured) or a lost/empty payload.
"""

import argparse
import csv
import json
import sys
from pathlib import Path
from typing import Any, Iterable


def _walk_json(value: Any, path: str, empty: list[str], zeros: list[str],
               empty_strings: list[str], max_items: int) -> None:
    if isinstance(value, dict):
        if not value:
            empty.append(path)
        for key, item in value.items():
            _walk_json(item, f"{path}.{key}", empty, zeros, empty_strings, max_items)
    elif isinstance(value, list):
        if not value:
            empty.append(path)
        for index, item in enumerate(value[:max_items]):
            _walk_json(item, f"{path}[{index}]", empty, zeros, empty_strings, max_items)
    elif isinstance(value, str):
        if value == "":
            empty_strings.append(path)
    elif isinstance(value, (int, float)) and not isinstance(value, bool):
        if value == 0:
            zeros.append(path)


def _scan_csv(path: Path, max_items: int) -> dict[str, Any]:
    result: dict[str, Any] = {"file": str(path)}
    empty_cells: list[str] = []
    zero_cells: list[str] = []
    rows = 0
    try:
        with path.open("r", encoding="utf-8-sig", newline="") as handle:
            reader = csv.DictReader(handle)
            if reader.fieldnames is None:
                result["error"] = "sem header"
                return result
            for row in reader:
                rows += 1
                if rows > max_items:
                    break
                for key, value in row.items():
                    if value is None or value == "":
                        empty_cells.append(f"row{rows}.{key}")
                    else:
                        try:
                            number = float(value)
                        except ValueError:
                            continue
                        if number == 0:
                            zero_cells.append(f"row{rows}.{key}")
    except Exception as exc:  # noqa: BLE001 - report per-file, keep going
        result["error"] = str(exc)
        return result
    result["rows"] = rows
    result["empty_cells"] = empty_cells[:100]
    result["zero_cells"] = zero_cells[:100]
    return result


def scan_paths(paths: Iterable[Path], max_items: int) -> dict[str, Any]:
    files = list(paths)
    report: dict[str, Any] = {
        "files": [],
        "totals": {
            "files": len(list(paths)),
            "json": 0,
            "csv": 0,
            "empty_containers": 0,
            "zero_candidates": 0,
            "empty_strings": 0,
            "csv_empty_cells": 0,
            "csv_zero_cells": 0,
        },
        "review": [],
    }
    for path in files:
        if not path.exists():
            report["files"].append({"file": str(path), "error": "nao existe"})
            continue
        if path.suffix.lower() == ".json":
            report["totals"]["json"] += 1
            try:
                data = json.loads(path.read_text(encoding="utf-8-sig"))
            except Exception as exc:  # noqa: BLE001
                report["files"].append({"file": str(path), "error": f"invalid json: {exc}"})
                continue
            empty: list[str] = []
            zeros: list[str] = []
            empty_strings: list[str] = []
            _walk_json(data, "root", empty, zeros, empty_strings, max_items)
            report["totals"]["empty_containers"] += len(empty)
            report["totals"]["zero_candidates"] += len(zeros)
            report["totals"]["empty_strings"] += len(empty_strings)
            report["files"].append({
                "file": str(path),
                "kind": "json",
                "empty_containers": len(empty),
                "zero_candidates": len(zeros),
                "empty_strings": len(empty_strings),
                "samples": {"empty": empty[:20], "zero": zeros[:20], "empty_string": empty_strings[:20]},
            })
            if empty or zeros or empty_strings:
                report["review"].append({
                    "file": str(path),
                    "empty_containers": len(empty),
                    "zero_candidates": len(zeros),
                    "empty_strings": len(empty_strings),
                })
        elif path.suffix.lower() == ".csv":
            report["totals"]["csv"] += 1
            result = _scan_csv(path, max_items)
            report["totals"]["csv_empty_cells"] += len(result.get("empty_cells", []))
            report["totals"]["csv_zero_cells"] += len(result.get("zero_cells", []))
            report["files"].append(result)
            if result.get("empty_cells") or result.get("zero_cells"):
                report["review"].append({
                    "file": str(path),
                    "csv_empty_cells": len(result.get("empty_cells", [])),
                    "csv_zero_cells": len(result.get("zero_cells", [])),
                })
        else:
            report["files"].append({"file": str(path), "error": "nao e JSON/CSV"})
    return report


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--paths", nargs="+", required=True, help="JSON/CSV files to scan")
    parser.add_argument("--max-items", type=int, default=5000, help="max items per list/CSV rows")
    parser.add_argument("--json-out", help="optional private JSON report path")
    parser.add_argument("--fail-on-empty", action="store_true",
                        help="exit 1 if any empty dict/list is found")
    args = parser.parse_args()

    report = scan_paths([Path(p) for p in args.paths], args.max_items)
    print(json.dumps(report, ensure_ascii=False, indent=2))
    if args.json_out:
        Path(args.json_out).write_text(
            json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
        )
    if args.fail_on_empty and report["totals"]["empty_containers"]:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())