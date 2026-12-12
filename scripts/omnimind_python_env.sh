#!/usr/bin/env bash
# Cria/atualiza o venv DO SISTEMA OmniMind (não é o venv do Hermes CLI).
# Hermes tem o próprio venv em ~/.hermes/installs/...; não compartilhar.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VENV="${OMNI_VENV:-/content/venvs/omnimind}"
PYTHON="${OMNI_PYTHON:-/usr/bin/python3.12}"

uv venv --python "$PYTHON" "$VENV"
uv pip install --python "$VENV/bin/python" -r "$ROOT/requirements.txt"

echo "system venv: $VENV ($("$VENV/bin/python" -V 2>&1))"
echo "NÃO use o venv do Hermes para o sistema."