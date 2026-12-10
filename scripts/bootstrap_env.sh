#!/usr/bin/env bash
# Create/validate an isolated runtime environment from a pinned requirements file.
#
# Usage:
#   scripts/bootstrap_env.sh --check
#   scripts/bootstrap_env.sh --install
#   scripts/bootstrap_env.sh --install --requirements requirements-ci.txt \
#       --venv /tmp/omnimind-ci-venv --report /tmp/omnimind/runtime_ci.json
#
# The script is fail-closed: any missing package, version mismatch, import error
# or broken pip check exits non-zero. It never mutates data directories.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VENV="$ROOT/.venv"
REQ="$ROOT/requirements-runtime.txt"
PYTHON="${PYTHON:-python3}"
REPORT="${REPORT:-/tmp/omnimind/runtime_env_report.json}"
MODE="check"
FORCE=0

while [[ $# -gt 0 ]]; do
  case "$1" in
    --install) MODE="install" ;;
    --check) MODE="check" ;;
    --venv) VENV="$2"; shift ;;
    --requirements) REQ="$2"; shift ;;
    --python) PYTHON="$2"; shift ;;
    --report) REPORT="$2"; shift ;;
    --force) FORCE=1 ;;
    -h|--help)
      sed -n '2,22p' "${BASH_SOURCE[0]}"
      exit 0
      ;;
    *)
      echo "unknown argument: $1" >&2
      exit 2
      ;;
  esac
  shift
done

mkdir -p "$(dirname "$REPORT")"

if [[ "$MODE" == "install" ]]; then
  if [[ -x "$VENV/bin/python" && "$FORCE" -eq 0 ]]; then
    PY="$VENV/bin/python"
  else
    echo "== creating venv: $VENV =="
    "$PYTHON" -m venv "$VENV"
    PY="$VENV/bin/python"
  fi
  echo "== installing pinned requirements: $REQ =="
  "$PY" -m pip install --upgrade pip
  "$PY" -m pip install -r "$REQ"
  "$PY" -m pip check
  if ! "$PY" "$ROOT/scripts/runtime_doctor.py" --requirements "$REQ" --strict-pip-check --json > "$REPORT"; then
    echo "RUNTIME_CHECK_FAILED" >&2
    cat "$REPORT" >&2
    exit 1
  fi
  "$PY" "$ROOT/scripts/runtime_doctor.py" --requirements "$REQ"
  echo "report: $REPORT"
  echo "install ok; data directories untouched"
  exit 0
fi

# check mode: prefer the project venv when present, otherwise the current interpreter.
if [[ -x "$VENV/bin/python" ]]; then
  PY="$VENV/bin/python"
else
  PY="$PYTHON"
  echo "venv ausente em $VENV; usando $PY (rode --install para criar o venv)" >&2
fi

if ! "$PY" "$ROOT/scripts/runtime_doctor.py" --requirements "$REQ" --json > "$REPORT"; then
  echo "RUNTIME_CHECK_FAILED" >&2
  cat "$REPORT" >&2
  exit 1
fi
"$PY" "$ROOT/scripts/runtime_doctor.py" --requirements "$REQ"
echo "report: $REPORT"
echo "check ok; data directories untouched"