#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Anti-regression lint: forbid hardcoded `/content/...` literals in Rust production code."""
from __future__ import annotations

import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
ALLOWLIST = {
    # Intentional redaction prefix in music-resonance sanitizer:
    "crates/omnimind-music-resonance/src/types.rs:234",
}

STR_RE = re.compile(r'"/content/[^"]*"')


def scan_file(path: pathlib.Path, rel: str) -> list[str]:
    hits: list[str] = []
    in_test_mod = False
    test_depth = 0
    pending_test = False

    for lineno, raw in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        stripped = raw.strip()
        if stripped.startswith("//") or stripped.startswith("//!"):
            continue
        if "#[cfg(test)]" in stripped:
            pending_test = True
        if pending_test and "{" in stripped:
            in_test_mod = True
            pending_test = False
            test_depth = stripped.count("{") - stripped.count("}")
            if test_depth <= 0:
                in_test_mod = False
            continue
        if in_test_mod:
            test_depth += stripped.count("{") - stripped.count("}")
            if test_depth <= 0:
                in_test_mod = False
            continue

        code_part = raw.split("//", 1)[0]
        if STR_RE.search(code_part):
            key = f"{rel}:{lineno}"
            if key not in ALLOWLIST:
                hits.append(f"{key}: {stripped}")
    return hits


def main() -> int:
    all_hits: list[str] = []
    for base in (ROOT / "crates", ROOT / "dlport" / "crates"):
        if not base.is_dir():
            continue
        for rs in sorted(base.glob("*/src/**/*.rs")):
            rel = rs.relative_to(ROOT).as_posix()
            all_hits.extend(scan_file(rs, rel))
    if all_hits:
        print("Hardcoded /content/ literals found in Rust production code:", file=sys.stderr)
        for h in all_hits:
            print(" ", h, file=sys.stderr)
        return 1
    print("check_no_colab_paths: OK (0 disallowed /content/ literals in Rust src)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
