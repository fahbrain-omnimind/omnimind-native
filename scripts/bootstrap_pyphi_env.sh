#!/usr/bin/env bash
# Create/verify the separate PyPhi 3.9 environment.
# PyPhi 1.2.0 imports `collections.Iterable`, removed from Python 3.10+.
# The full 3.14 runtime must not include pyphi; use this env for the mesh lane.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VENV="${VENV:-$ROOT/.venv-pyphi39}"
PY="${PY:-3.9}"
REQ="$ROOT/requirements-pyphi.txt"

if [[ "${1:-}" == "--check" ]]; then
  "$VENV/bin/python" - <<'PY'
import sys, pyphi
print("python", sys.version.split()[0])
print("pyphi", pyphi.__version__)
print("path", pyphi.__file__)
PY
  exit 0
fi

if command -v uv >/dev/null 2>&1; then
  uv venv --python "$PY" "$VENV"
  uv pip install --python "$VENV/bin/python" -r "$REQ"
else
  "$PY" -m venv "$VENV"
  "$VENV/bin/pip" install -r "$REQ"
fi

"$VENV/bin/python" - <<'PY'
import sys, pyphi
print("PyPhi environment OK")
print("python", sys.version.split()[0])
print("pyphi", pyphi.__version__)
PY