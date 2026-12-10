#!/usr/bin/env bash
# SPDX-License-Identifier: CC-BY-NC-ND-4.0
# Sobe o Erika 27B (qwen35) + llama-server patched (cb_eval) na GPU, com
# preflight, health, smoke de chat/telemetry/NPZ e parada por --stop/--once.
#
# Este e o servidor de ATIVACAO/EXTRACAO (erika_gguf_server em omni_worker),
# nao o servidor de controle FastAPI (:8081) nem a topologia dual-brain Gemma
# do omni_worker/scripts/start_omni_worker.sh.
#
# Uso:
#   scripts/run_erika_27b.sh              # sobe, checa, deja rodando
#   scripts/run_erika_27b.sh --once       # sobe, smoke e encerra (sem orfaos)
#   scripts/run_erika_27b.sh --stop       # mata PIDs/logs do RUN_DIR
#
# Env: PORT (8098), LLAMA_PORT (18098), NGL (99), CTX (4096),
#      MODEL, RUN_DIR, OMNI_LLAMA_DIR, VENV_PYTHON.

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
WORKER="${OMNI_WORKER_ROOT:-/content/omni_worker}"
MODEL="${MODEL:-/content/models/erika-qwen38-q4_k_m/erika-qwen38-27b-uncensored-agentic-Q4_K_M.gguf}"
LLAMA_DIR="${OMNI_LLAMA_DIR:-/content/llama.cpp}"
LLAMA_BIN="$LLAMA_DIR/build/bin/llama-server"
PORT="${PORT:-8098}"
LLAMA_PORT="${LLAMA_PORT:-18098}"
NGL="${NGL:-99}"
CTX="${CTX:-4096}"
RUN_DIR="${RUN_DIR:-/tmp/omnimind/erika27b}"
VENV_PYTHON="${VENV_PYTHON:-python3}"
MODE="run"

for arg in "$@"; do
  case "$arg" in
    --once) MODE="once" ;;
    --stop) MODE="stop" ;;
    -h|--help) sed -n '2,22p' "${BASH_SOURCE[0]}"; exit 0 ;;
    *) echo "unknown arg: $arg" >&2; exit 2 ;;
  esac
done

mkdir -p "$RUN_DIR/vectors" "$RUN_DIR/logs"
SERVER_PID_FILE="$RUN_DIR/erika-server.pid"
LLAMA_PID_FILE="$RUN_DIR/llama-server.pid"

stop_all() {
  for pf in "$SERVER_PID_FILE" "$LLAMA_PID_FILE"; do
    if [[ -f "$pf" ]]; then
      pid="$(cat "$pf" 2>/dev/null || true)"
      if [[ -n "${pid:-}" ]] && kill -0 "$pid" 2>/dev/null; then kill "$pid" 2>/dev/null || true; fi
      rm -f "$pf"
    fi
  done
  pkill -f "llama-server.*$LLAMA_PORT" 2>/dev/null || true
}

if [[ "$MODE" = "stop" ]]; then
  stop_all
  echo "stopped (best effort)"
  exit 0
fi

if curl -sf -m 2 "http://127.0.0.1:$PORT/v1/models" >/dev/null 2>&1; then
  echo "ERROR: something is already listening on :$PORT (use --stop or change PORT)" >&2
  exit 1
fi
if curl -sf -m 2 "http://127.0.0.1:$LLAMA_PORT/health" >/dev/null 2>&1; then
  echo "ERROR: llama already listening on :$LLAMA_PORT (use --stop or change LLAMA_PORT)" >&2
  exit 1
fi

echo "== preflight =="
echo "GPU: $(nvidia-smi --query-gpu=name,memory.total --format=csv,noheader 2>/dev/null || echo 'NO GPU')"
if [[ ! -x "$LLAMA_BIN" ]]; then
  echo "ERROR: $LLAMA_BIN ausente. Build com patch cb_eval (docs/ERIKA_27B_EXTRACTION.md)." >&2
  exit 1
fi
if ! grep -q "OMNI_SERVER_MPS_BIN" "$LLAMA_DIR/common/common.cpp" 2>/dev/null; then
  echo "ERROR: patch cb_eval nao encontrado em $LLAMA_DIR/common/common.cpp." >&2
  exit 1
fi
if [[ ! -f "$MODEL" ]]; then
  echo "ERROR: modelo nao encontrado: $MODEL" >&2
  exit 1
fi
if [[ ! -f "$WORKER/src/omni_coworker/server/erika_gguf_server.py" ]]; then
  echo "ERROR: erika_gguf_server.py nao encontrado em $WORKER." >&2
  exit 1
fi
echo "model: $MODEL"
echo "llama: $LLAMA_BIN (ngl=$NGL ctx=$CTX ports $PORT/$LLAMA_PORT)"
echo "run:   $RUN_DIR"

cd "$RUN_DIR"
export PYTHONPATH="$WORKER/src${PYTHONPATH:+:$PYTHONPATH}"
export OMNI_LLAMA_DIR="$LLAMA_DIR"
export ERIKA_ACTIVATIONS_LOG="$RUN_DIR/activations.jsonl"
export OMNI_ACT_VEC_DIR="$RUN_DIR/vectors"

nohup "$VENV_PYTHON" -m omni_coworker.server.erika_gguf_server \
  --model-path "$MODEL" \
  --model-id erika-27b \
  --port "$PORT" \
  --llama-port "$LLAMA_PORT" \
  --n-gpu-layers "$NGL" \
  --ctx-size "$CTX" \
  > "$RUN_DIR/logs/erika.log" 2>&1 &
echo $! > "$SERVER_PID_FILE"

UP=0
for i in $(seq 1 240); do
  if curl -sf -m 2 "http://127.0.0.1:$PORT/v1/models" >/dev/null 2>&1; then UP=1; echo "UP after ${i}s"; break; fi
  if ! kill -0 "$(cat "$SERVER_PID_FILE")" 2>/dev/null; then
    echo "ERROR: Erika morreu; log:" >&2
    tail -40 "$RUN_DIR/logs/erika.log" >&2
    exit 1
  fi
  sleep 1
done
if [[ "$UP" != "1" ]]; then
  echo "ERROR: timeout de health; log:" >&2
  tail -60 "$RUN_DIR/logs/erika.log" >&2
  exit 1
fi

echo "== smoke chat =="
curl -s -X POST "http://127.0.0.1:$PORT/v1/chat/completions" \
  -H 'content-type: application/json' \
  -d '{"model":"erika-27b","messages":[{"role":"user","content":"Fale portugues: qual e a capital da Fransa? Responda em uma frase."}],"max_tokens":128,"temperature":0}' \
  > "$RUN_DIR/chat.json"
python3 - <<'PY' "$RUN_DIR/chat.json"
import json, sys
d = json.load(open(sys.argv[1]))
ch = (d.get("choices") or [{}])[0]
msg = ch.get("message", {})
tel = d.get("telemetry") or {}
mps = tel.get("mps_layer") or {}
print("finish_reason:", ch.get("finish_reason"))
print("content:", repr(msg.get("content"))[:400])
print("attn_source:", tel.get("attn_source"))
print("chi_eff_mean:", mps.get("chi_eff_mean"))
print("svd_entropy_mean:", mps.get("svd_entropy_mean"))
print("npz_files:", len(__import__("glob").glob("/tmp/omnimind/erika27b/vectors/*.npz")) if __import__("os").path.isdir("/tmp/omnimind/erika27b/vectors") else 0)
if not ch.get("finish_reason") == "stop" or not msg.get("content"):
    print("SMOKE_WARN: resposta vazia/sem stop (ver log/telemetry)")
PY

echo "== artifacts =="
ls -lt "$RUN_DIR/vectors" 2>/dev/null | head -3 || true
tail -1 "$RUN_DIR/activations.jsonl" 2>/dev/null | python3 -c "import json,sys; d=json.loads(sys.stdin.read()); print('activation_keys:', list(d)); print('attn_source:', d.get('attn_source'))" 2>/dev/null || true

if [[ "$MODE" = "once" ]]; then
  stop_all
  echo "smoke ok; stopped (--once)"
  exit 0
fi

echo "running: Erika :$PORT pid $(cat "$SERVER_PID_FILE"), llama :$LLAMA_PORT (check $RUN_DIR/logs/erika.log)"
echo "stop: scripts/run_erika_27b.sh --stop"