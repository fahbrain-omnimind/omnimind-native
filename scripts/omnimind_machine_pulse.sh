#!/usr/bin/env bash
# Stopgap: mantém machine_ternary_state fresco no control plane.
# O correto é um serviço nativo de máquina; isto existe até ele.
set -euo pipefail
PORT="${OMNI_ERIKA_PORT:-8081}"
INTERVAL="${OMNI_MACHINE_PULSE_S:-60}"
while true; do
  curl -fsS -m 5 "http://127.0.0.1:${PORT}/machine/ternary" >/dev/null 2>&1 || true
  sleep "$INTERVAL"
done