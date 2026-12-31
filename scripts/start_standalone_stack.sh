#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Standalone launcher for OmniMind Native (CLI-agnostic, detached via setsid nohup).
# Works without systemd and without tying daemon lifetimes to any agent CLI
# (`agy`, `hermes`, `kilo`, `opencode`, etc.).
#
# Usage:
#   ./scripts/start_standalone_stack.sh
#   ERIKA_UPSTREAM_URL=http://127.0.0.1:11434 ERIKA_MODEL_ID=qwen2.5:14b ./scripts/start_standalone_stack.sh

set -euo pipefail

if [[ -f /content/omnimind_env.sh ]]; then
  # shellcheck disable=SC1091
  source /content/omnimind_env.sh
fi

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export OMNIMIND_RUN_ROOT="${OMNIMIND_RUN_ROOT:-${REPO_ROOT}/data/run}"
export OMNIMIND_COUPLE_SPIKING_BOUNDED="${OMNIMIND_COUPLE_SPIKING_BOUNDED:-1}"
export ERIKA_UPSTREAM_URL="${ERIKA_UPSTREAM_URL:-http://127.0.0.1:8098}" # NOSONAR: loopback IPC
export ERIKA_MODEL_ID="${ERIKA_MODEL_ID:-ternary-bonsai-27b}"
export ERIKA_HOST="${ERIKA_HOST:-127.0.0.1}"
export ERIKA_PORT="${ERIKA_PORT:-8081}"
LOG_DIR="${OMNIMIND_LOG_DIR:-/tmp/omnimind/logs}"
PY_BIN="${OMNI_PYTHON:-/content/venvs/omnimind/bin/python}"
BIN_DIR="${REPO_ROOT}/target/release"

mkdir -p "$OMNIMIND_RUN_ROOT" "$LOG_DIR" "${REPO_ROOT}/runtime_config/kernel_ternary" "${REPO_ROOT}/runtime_config/shm"

for svc in shm vector ternary septenary workspace affect kernel-core mesh admissibility consciousness iit bayesian shadow integration-loop; do
  exe="${BIN_DIR}/omnimind-${svc}-service"
  if [[ -x "$exe" ]] && ! pgrep -f "${exe}" >/dev/null; then
    if [[ "$svc" == "shadow" ]]; then
      setsid nohup "$exe" --interval-ms 2000 --state-dir "${OMNIMIND_RUN_ROOT}/${svc}" --mode full-twin </dev/null >"${LOG_DIR}/${svc}.log" 2>&1 &
    else
      setsid nohup "$exe" --interval-ms 2000 --state-dir "${OMNIMIND_RUN_ROOT}/${svc}" </dev/null >"${LOG_DIR}/${svc}.log" 2>&1 &
    fi
  fi
done

if [[ -x "${BIN_DIR}/omnimind-gemelo-daemon" ]] && ! pgrep -f "${BIN_DIR}/[o]mnimind-gemelo-daemon" >/dev/null; then
  setsid nohup "${BIN_DIR}/omnimind-gemelo-daemon" \
    --mode observer \
    --project-root "$REPO_ROOT" \
    --kernel-ternary local \
    --kernel-ternary-write "${REPO_ROOT}/runtime_config/kernel_ternary/ternary" \
    --kernel-ternary-read "${REPO_ROOT}/runtime_config/kernel_ternary/ternary_state" \
    --shm-path "${REPO_ROOT}/runtime_config/shm/omnimind_gemelo_observer.bin" \
    --db-path "${REPO_ROOT}/data/monitor/sovereign_gemelo_runtime.sqlite" \
    --kernel-ternary-env simulated \
    </dev/null >"${LOG_DIR}/gemelo.log" 2>&1 &
fi

if ! pgrep -f "[u]vicorn server.erika_server:app" >/dev/null; then
  setsid nohup "$PY_BIN" -m uvicorn server.erika_server:app \
    --host "$ERIKA_HOST" --port "$ERIKA_PORT" --app-dir "$REPO_ROOT" \
    </dev/null >"${LOG_DIR}/erika_server.log" 2>&1 &
fi

echo "OmniMind standalone stack started (OMNIMIND_RUN_ROOT=${OMNIMIND_RUN_ROOT}, upstream=${ERIKA_UPSTREAM_URL}, gateway=${ERIKA_HOST}:${ERIKA_PORT}/v1)."
