#!/usr/bin/env bash
# Realidade da VM: QEMU TCG (sem KVM) com CPU max, SMP e VNC.
# Uso:
#   scripts/qemu_vm_reality.sh --disk disco.qcow2 [--mem 4G] [--smp 2] [--vnc :0] [-- extra qemu args]
set -euo pipefail

DISK=""
MEM="4G"
SMP="2"
VNC=":0"
EXTRA=()

usage() {
  sed -n '2,8p' "$0"
  exit 2
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --disk) DISK="${2:-}"; shift 2 ;;
    --mem) MEM="${2:-}"; shift 2 ;;
    --smp) SMP="${2:-}"; shift 2 ;;
    --vnc) VNC="${2:-}"; shift 2 ;;
    --) shift; EXTRA=("$@"); break ;;
    -h|--help) usage ;;
    *) echo "argumento desconhecido: $1" >&2; usage ;;
  esac
done

[[ -n "$DISK" ]] || { echo "ERRO: --disk é obrigatório" >&2; usage; }
[[ -f "$DISK" ]] || { echo "ERRO: disco não existe: $DISK" >&2; exit 1; }
command -v qemu-system-x86_64 >/dev/null || { echo "ERRO: qemu-system-x86_64 ausente" >&2; exit 1; }

if [[ -e /dev/kvm ]]; then
  echo "AVISO: /dev/kvm presente; este script força TCG para refletir a VM sem KVM." >&2
fi

set -x
exec qemu-system-x86_64 \
  -M q35 \
  -m "$MEM" \
  -cpu max \
  -smp "$SMP" \
  -accel tcg,thread=multi \
  -hda "$DISK" \
  -vnc "$VNC" \
  "${EXTRA[@]}"
