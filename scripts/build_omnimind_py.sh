#!/usr/bin/env bash
# Build/install the PyO3 extension with maturin, then smoke-test the import.
# Do not use `cargo build` for the cdylib: it does not link libPython and fails
# with undefined symbols (PyEval_SaveThread, PyUnicode_AsUTF8AndSize, ...).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VENV="${VENV:-$ROOT/.venv-tools}"
CRATE="$ROOT/crates/omnimind-py"

if [[ ! -x "$VENV/bin/maturin" ]]; then
  echo "missing $VENV/bin/maturin; install requirements-tools.txt first:" >&2
  echo "  scripts/bootstrap_env.sh --install --requirements requirements-tools.txt --venv $VENV" >&2
  exit 2
fi

cd "$CRATE"
VIRTUAL_ENV="$VENV" PATH="$VENV/bin:$PATH" "$VENV/bin/maturin" develop --release
"$VENV/bin/python" - <<'PY'
import omnimind_native
print("omnimind_native import OK")
print("klene_and:", omnimind_native.kleene_and([1, 1, -1, 0], [0, -1, 0, 0]))
PY