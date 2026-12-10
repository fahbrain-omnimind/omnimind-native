#!/usr/bin/env bash
# SPDX-License-Identifier: CC-BY-NC-ND-4.0
# Fail if the `zip` crate is older than the advisory-fixed 9.0.5.
# The repo uses zip only for writing NPZ (ZIP) in omnimind-mps-export, but the
# dependency is still compiled and future extraction must use the fixed release.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
export PATH="${HOME}/.cargo/bin:${PATH}"

VER="$(cargo tree -p omnimind-shadow -i zip --prefix none 2>/dev/null | awk '/^zip / {print $2; exit}')"
if [[ -z "${VER:-}" ]]; then
  echo "ERROR: zip crate not found in omnimind-shadow dependency graph" >&2
  exit 1
fi
echo "zip=$VER"

python3 - "$VER" <<'PY'
import sys

raw = sys.argv[1].lstrip("v")
try:
    version = tuple(int(part) for part in raw.split(".")[:3])
except ValueError:
    raise SystemExit(f"ERROR: cannot parse zip version {sys.argv[1]!r}")
if version < (9, 0, 5):
    raise SystemExit(
        f"ERROR: zip {sys.argv[1]} is vulnerable; fixed in 9.0.5 "
        "(and 9.9.0 is current). Upgrade crates/omnimind-shadow/Cargo.toml."
    )
print("zip security gate OK (>= 9.0.5)")
PY