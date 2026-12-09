#!/usr/bin/env bash
# SPDX-License-Identifier: CC-BY-NC-ND-4.0
# Sobe o servidor Erika de controle (FastAPI) do omnimind-native.
#
# Env: OMNI_ERIKA_HOST (0.0.0.0), OMNI_ERIKA_PORT (8081),
#      OMNI_PROJECT_ROOT, OMNI_DAEMON_BIN, OMNI_GEMELO_DB,
#      OMNI_MACHINE_TERNARY_DB, OMNI_KERNEL_TERNARY_WRITE/READ,
#      OMNI_GEMELO_SHM, ERIKA_UPSTREAM_URL, ERIKA_MODEL_ID, ...

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

export OMNI_PROJECT_ROOT="${OMNI_PROJECT_ROOT:-$ROOT}"
export OMNI_DAEMON_BIN="${OMNI_DAEMON_BIN:-$ROOT/target/release/omnimind-gemelo-daemon}"
export OMNI_GEMELO_DB="${OMNI_GEMELO_DB:-$ROOT/data/monitor/sovereign_gemelo_runtime.sqlite}"
export OMNI_MACHINE_TERNARY_DB="${OMNI_MACHINE_TERNARY_DB:-$ROOT/data/monitor/machine_ternary.sqlite}"
export OMNI_KERNEL_TERNARY_WRITE="${OMNI_KERNEL_TERNARY_WRITE:-/proc/omnimind/ternary}"
export OMNI_KERNEL_TERNARY_READ="${OMNI_KERNEL_TERNARY_READ:-/proc/omnimind/ternary_state}"
export OMNI_ACT_VEC_DIR="${OMNI_ACT_VEC_DIR:-$ROOT/data/monitor/activation_vectors}"

exec uvicorn server.erika_server:app \
  --host "${OMNI_ERIKA_HOST:-0.0.0.0}" \
  --port "${OMNI_ERIKA_PORT:-8081}" \
  --app-dir "$ROOT"
