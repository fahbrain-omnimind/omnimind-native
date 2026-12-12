#!/usr/bin/env bash
# Dual-mode: systemd (máquina real) | supervisord (VM) | script (fallback).
# Uso: scripts/omnimind_dual_mode.sh {detect|start|stop|restart|status|logs}
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ACTION="${1:-status}"

detect() {
  if [[ -d /run/systemd/system ]] && command -v systemctl >/dev/null 2>&1; then
    echo systemd
  elif command -v supervisorctl >/dev/null 2>&1 && supervisorctl status >/dev/null 2>&1; then
    echo supervisor
  else
    echo script
  fi
}

MODE="${OMNIMIND_SUPERVISOR_MODE:-$(detect)}"

case "$MODE" in
  systemd)
    case "$ACTION" in
      detect) echo systemd ;;
      status) systemctl status 'omnimind-*' --no-pager || true ;;
      start) systemctl start 'omnimind-*.service' ;;
      stop) systemctl stop 'omnimind-*.service' ;;
      restart) systemctl restart 'omnimind-*.service' ;;
      logs) journalctl -u 'omnimind-*' -n 100 --no-pager ;;
      *) echo "ação inválida: $ACTION" >&2; exit 2 ;;
    esac
    ;;
  supervisor)
    case "$ACTION" in
      detect) echo supervisor ;;
      status) supervisorctl status 'omnimind:*' ;;
      start) supervisorctl start 'omnimind:*' ;;
      stop) supervisorctl stop 'omnimind:*' ;;
      restart) supervisorctl restart 'omnimind:*' ;;
      logs) for f in /tmp/omnimind/run/*/supervisor.log; do echo "--- $f"; tail -n 50 "$f"; done ;;
      *) echo "ação inválida: $ACTION" >&2; exit 2 ;;
    esac
    ;;
  script)
    case "$ACTION" in
      detect) echo script ;;
      status) "$ROOT/scripts/omnimind_vm_supervisor.sh" status all ;;
      start) "$ROOT/scripts/omnimind_vm_supervisor.sh" start all ;;
      stop) "$ROOT/scripts/omnimind_vm_supervisor.sh" stop all ;;
      restart) "$ROOT/scripts/omnimind_vm_supervisor.sh" restart all ;;
      logs) "$ROOT/scripts/omnimind_vm_supervisor.sh" logs all --lines 50 ;;
      *) echo "ação inválida: $ACTION" >&2; exit 2 ;;
    esac
    ;;
  *) echo "modo inválido: $MODE (use systemd|supervisor|script)" >&2; exit 2 ;;
esac