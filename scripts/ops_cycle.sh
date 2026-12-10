#!/usr/bin/env bash
# Cycle NPZ analysis + ops telemetry on the VM.
#
# Usage:
#   scripts/ops_cycle.sh                 # loop every 30 minutes
#   scripts/ops_cycle.sh --once          # one pass
#   scripts/ops_cycle.sh --interval 900  # custom loop interval
#
# The backup supervisor has its own 30-minute loop; this cycle keeps the
# NPZ analysis and telemetry snapshot fresh before/after each backup.
set -euo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
INTERVAL=1800
ONCE=0

while [[ $# -gt 0 ]]; do
  case "$1" in
    --once) ONCE=1; shift ;;
    --interval) INTERVAL="$2"; shift 2 ;;
    -h|--help) sed -n '2,12p' "$0"; exit 0 ;;
    *) echo "ERRO: argumento desconhecido: $1" >&2; exit 2 ;;
  esac
done

run_once() {
  echo "[ops-cycle] $(date -u +%Y-%m-%dT%H:%M:%SZ) analyzing NPZ"
  python3 "$REPO/scripts/analyze_npz_archive.py" \
    --out-dir /tmp/omnimind/npz_analysis || echo "[ops-cycle] ANALYZER FAILED" >&2

  echo "[ops-cycle] $(date -u +%Y-%m-%dT%H:%M:%SZ) telemetry"
  python3 "$REPO/scripts/ops_telemetry.py" \
    --out-dir /tmp/omnimind/ops_telemetry \
    --probe \
    || echo "[ops-cycle] TELEMETRY FAILED" >&2
}

if [[ "$ONCE" == "1" ]]; then
  run_once
  exit 0
fi

while true; do
  run_once
  sleep "$INTERVAL"
done
