#!/usr/bin/env bash
# Vendoriza módulos Apache-2.0 do Doxihewu-OmniMind-Kernel no omnimind-native.
# Uso: DOXIHEWU_ROOT=/caminho scripts/vendor_doxihewu.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SRC="${DOXIHEWU_ROOT:-/content/Doxihewu-OmniMind-Kernel}"
DST="$ROOT/vendor/doxihewu/src/kernel"

[[ -d "$SRC/.git" ]] || { echo "ERRO: repo kernel não encontrado: $SRC" >&2; exit 1; }
[[ -f "$SRC/LICENSE" ]] || { echo "ERRO: LICENSE ausente em $SRC" >&2; exit 1; }

MODULES=(
  kernel_compute
  freud10d
  sovereign_kuramoto
  somatic_daemon
  sovereign_daemon
)

mkdir -p "$DST"
for m in "${MODULES[@]}"; do
  [[ -d "$SRC/src/kernel/$m" ]] || { echo "ERRO: módulo ausente: $m" >&2; exit 1; }
  echo "vendor: $m"
  ( cd "$SRC" && tar -cf - --exclude='target' --exclude='.git' "src/kernel/$m" ) | ( cd "$ROOT/vendor/doxihewu" && tar -xf - )
done

cp "$SRC/LICENSE" "$ROOT/vendor/doxihewu/LICENSE"
[[ -f "$SRC/NOTICE" ]] && cp "$SRC/NOTICE" "$ROOT/vendor/doxihewu/NOTICE" || true

{
  echo "source: $SRC"
  echo "commit: $(git -C "$SRC" rev-parse HEAD)"
  echo "branch: $(git -C "$SRC" branch --show-current)"
  echo "date_utc: $(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "license: Apache-2.0"
  echo "modules: ${MODULES[*]}"
} > "$ROOT/vendor/doxihewu/PROVENANCE.txt"

echo "vendor pronto: $ROOT/vendor/doxihewu"
echo "NÃO é dependência Cargo ainda; integração de build é decisão separada."