#!/usr/bin/env bash
# Instalador do runtime OmniMind: compila crates, cria estado por usuário,
# descobre/restaura backup privado e sobe os serviços.
#
# Código é público; dados privados (DBs, Parquet, backup) ficam no state dir
# do usuário e no backup root informado — nunca no repositório.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DEFAULT_STATE="${HOME}/.local/share/omnimind"
if [[ -d /content && ! -d /run/systemd/system ]]; then
  DEFAULT_STATE="/tmp/omnimind"
fi
STATE="${OMNI_STATE_DIR:-${XDG_DATA_HOME:-$DEFAULT_STATE}}"
BACKUP_ROOT="${OMNI_BACKUP_ROOT:-}"
MODE="${OMNI_SUPERVISOR_MODE:-auto}"
BUILD=1
BUILD_LLAMA=1
RESTORE=1
PYTHON_ENV=1
VERIFY=0

usage() { sed -n '2,12p' "$0"; exit 2; }
while [[ $# -gt 0 ]]; do
  case "$1" in
    --state-dir) STATE="${2:?}"; shift 2 ;;
    --backup-root) BACKUP_ROOT="${2:?}"; shift 2 ;;
    --no-build) BUILD=0; shift ;;
    --no-llama) BUILD_LLAMA=0; shift ;;
    --no-restore) RESTORE=0; shift ;;
    --no-python) PYTHON_ENV=0; shift ;;
    --verify) VERIFY=1; shift ;;
    --supervisor|--script|--systemd) MODE="${1#--}"; shift ;;
    -h|--help) usage ;;
    *) echo "argumento desconhecido: $1" >&2; usage ;;
  esac
done

if [[ -n "$BACKUP_ROOT" ]] && command -v realpath >/dev/null 2>&1; then
  BACKUP_ROOT="$(realpath "$BACKUP_ROOT")"
fi

RUN="$STATE/run"
mkdir -p "$RUN" "$STATE/logs"
chmod 700 "$STATE" "$RUN" "$STATE/logs"

echo "== OmniMind install =="
echo "root:   $ROOT"
echo "state:  $STATE"
echo "backup: ${BACKUP_ROOT:-<não informado>}"

if [[ "$PYTHON_ENV" == "1" ]] && command -v uv >/dev/null 2>&1; then
  echo "== 1. python venvs (sistema + pyphi CPU) =="
  if [[ -x "$ROOT/scripts/omnimind_python_env.sh" ]]; then
    bash "$ROOT/scripts/omnimind_python_env.sh"
  fi
  PYPHI_VENV="${OMNI_PYPHI_VENV:-/content/venvs/pyphi}"
  PY313="$(command -v python3.13 || true)"
  if [[ -n "$PY313" && -f "$ROOT/requirements-iit4.txt" ]]; then
    uv venv --python "$PY313" "$PYPHI_VENV"
    uv pip install --python "$PYPHI_VENV/bin/python" -r "$ROOT/requirements-iit4.txt"
    echo "pyphi venv: $PYPHI_VENV ($("$PYPHI_VENV/bin/python" -V 2>&1))"
  fi
fi

if [[ "$BUILD" == "1" ]]; then
  export PATH="$HOME/.cargo/bin:$PATH"
  if ! command -v cargo >/dev/null 2>&1; then
    echo "== 1b. instalando Rust toolchain (rustup) =="
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --no-modify-path
    export PATH="$HOME/.cargo/bin:$PATH"
  fi
  command -v cargo >/dev/null || { echo "cargo ausente (source ~/.cargo/env)" >&2; exit 1; }
  echo "== 2. build release =="
  cargo build --release -p omnimind-integration-loop --bin omnimind-integration-loop-service
  cargo build --release -p omnimind-workspace-core --bin omnimind-workspace-service
  cargo build --release -p omnimind-kernel-core --bin omnimind-kernel-core-service
  cargo build --release -p omnimind-mesh --bin omnimind-mesh-service
  cargo build --release -p omnimind-ternary --bin omnimind-ternary-service
  cargo build --release -p omnimind-septenary --bin omnimind-septenary-service
  cargo build --release -p omnimind-vector --bin omnimind-vector-service
  cargo build --release -p omnimind-admissibility --bin omnimind-admissibility-service
  cargo build --release -p omnimind-shm --bin omnimind-shm-service
  cargo build --release -p omnimind-affect --bin omnimind-affect-service
  cargo build --release -p omnimind-bayesian --bin omnimind-bayesian-service
  cargo build --release -p omnimind-consciousness --bin omnimind-consciousness-service
  cargo build --release -p omnimind-iit --bin omnimind-iit-service
  cargo build --release -p omnimind-shadow --bin omnimind-shadow-service
  cargo build --release -p omnimind-shadow --bin omnimind-gemelo-daemon

  SYS_PY="${OMNI_VENV:-/content/venvs/omnimind}/bin/python"
  if [[ -x "$SYS_PY" ]]; then
    echo "== 2b. build omnimind-py contra $SYS_PY =="
    PYO3_PYTHON="$SYS_PY" cargo build --release -p omnimind-py
    SITE_PKG="$("$SYS_PY" -c 'import site; print(site.getsitepackages()[0])')"
    ln -sf "$ROOT/target/release/libomnimind_native.so" "$SITE_PKG/omnimind_native.so"
  fi
fi

if [[ "$BUILD_LLAMA" == "1" ]] && command -v nvcc >/dev/null 2>&1 && [[ -x "$ROOT/scripts/build_llama_cb_eval.sh" ]]; then
  if [[ ! -x "${OMNI_LLAMA_CPP_DIR:-/content/llama.cpp}/build/bin/llama-server" ]]; then
    echo "== 2c. build llama-server (cb_eval + steering) =="
    bash "$ROOT/scripts/build_llama_cb_eval.sh"
  fi
fi

if [[ "$RESTORE" == "1" && -n "$BACKUP_ROOT" ]]; then
  echo "== restore (somente se state vazio) =="
  if [[ -z "$(find "$RUN" -mindepth 1 -maxdepth 1 -print -quit)" ]]; then
    "$ROOT/scripts/omnimind_boot_restore.sh" --run-root "$RUN" --gdrive-root "$BACKUP_ROOT"
  else
    echo "state já tem dados; restore pulado (use --replace manualmente se necessário)"
  fi
fi

echo "== serviços =="
if [[ "$MODE" == "systemd" ]]; then
  command -v systemctl >/dev/null || { echo "systemctl ausente" >&2; exit 1; }
  if [[ "$(id -u)" != "0" ]]; then
    echo "systemd: rode como root (ou via sudo) para instalar a unit." >&2
    exit 1
  fi
  UNIT_DIR="${OMNI_SYSTEMD_DIR:-/etc/systemd/system}"
  mkdir -p "$UNIT_DIR"
  PYTHON="${OMNI_PYTHON:-python3}"
  UNIT_STAGE="$STATE/systemd"
  "$PYTHON" "$ROOT/scripts/omnimind_systemd_units.py" \
    --root "$ROOT" --state-dir "$STATE" --out "$UNIT_STAGE" >/dev/null
  install -m 0644 "$UNIT_STAGE"/omnimind-*.service "$UNIT_DIR/"
  systemctl daemon-reload
  for unit in "$UNIT_STAGE"/omnimind-*.service; do
    systemctl enable "$(basename "$unit")"
  done
  echo "systemd: $(find "$UNIT_STAGE" -maxdepth 1 -name 'omnimind-*.service' | wc -l) units instaladas; inicie com systemctl start omnimind-<run_id>"
elif command -v supervisord >/dev/null 2>&1; then
  echo "supervisord detectado; configure $STATE/run no supervisor."
  echo "Exemplo de unit: deploy/systemd/omnimind-*.service"
else
  "$ROOT/scripts/omnimind_vm_supervisor.sh" start all || true
fi

if [[ "$VERIFY" == "1" ]]; then
  echo "== 5. verificação pós-subida =="
  "$ROOT/scripts/omnimind_vm_supervisor.sh" status all || true
  bash "$ROOT/scripts/security_check.sh"
  SYS_PY="${OMNI_VENV:-/content/venvs/omnimind}/bin/python"
  if [[ -x "$SYS_PY" ]] && "$SYS_PY" -m pytest --version >/dev/null 2>&1; then
    "$SYS_PY" -m pytest "$ROOT/tests/test_erika_server.py" "$ROOT/tests/test_knowledge.py" -q
  fi
fi

echo "pronto. doctor: scripts/omnimind_runtime_doctor.py --interval 3"
echo "Dados privados: $STATE (nunca no repositório)."