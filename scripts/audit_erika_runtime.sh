#!/usr/bin/env bash
# Auditoria read-only do runtime Erika/control/LLM no VM (Colab/L4).
#
# Verifica processos, ports, health, GPU/RAM/disk, o trio ternário (simulado
# ou /proc), o audit_kernel_system.py (SQLite/daemon/proc) e o estado ALSA
# (headless esperado: sem /dev/snd). Não escreve nos alvos; só relatório em
# /tmp/omnimind/audits/ (ou $OMNI_AUDIT_DIR).
#
# Uso:
#   scripts/audit_erika_runtime.sh
#   OMNI_AUDIT_DIR=/content/drive/MyDrive/audits scripts/audit_erika_runtime.sh
#
# Exit 0 = sem FAIL; 1 = ao menos um FAIL. WARN não bloqueia.
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT_DIR="${OMNI_AUDIT_DIR:-/tmp/omnimind/audits}"
mkdir -p "$OUT_DIR"
TS="$(date -u +%Y%m%dT%H%M%SZ)"
MD="$OUT_DIR/runtime_${TS}.md"
JSON="$OUT_DIR/runtime_${TS}.json"
ERIKA_PORT="${ERIKA_PORT:-8098}"
CONTROL_PORT="${CONTROL_PORT:-8081}"
LLAMA_PORT="${LLAMA_PORT:-18098}"
GEMELO_DB="${OMNI_GEMELO_DB:-$ROOT/data/monitor/sovereign_gemelo_runtime.sqlite}"
MACHINE_DB="${OMNI_MACHINE_TERNARY_DB:-$ROOT/data/monitor/machine_ternary.sqlite}"
KERNEL_READ="${OMNI_KERNEL_TERNARY_READ:-/tmp/omnimind/omnimind/ternary_state}"
DAEMON_BIN="${OMNI_DAEMON_BIN:-$ROOT/target/release/omnimind-gemelo-daemon}"

control_curl() {
  local args=()
  if [[ -n "${OMNI_ERIKA_API_TOKEN:-}" ]]; then
    args=(-H "Authorization: Bearer ${OMNI_ERIKA_API_TOKEN}")
  elif [[ -n "${OMNI_ERIKA_API_TOKEN_FILE:-}" && -r "${OMNI_ERIKA_API_TOKEN_FILE}" ]]; then
    args=(-H "Authorization: Bearer $(<"${OMNI_ERIKA_API_TOKEN_FILE}")")
  fi
  if [[ "${#args[@]}" -gt 0 ]]; then
    curl -s "${args[@]}" "$@"
  else
    curl -s "$@"
  fi
}

FAIL=0
WARN=0
OK=0
ROWS=""

add() { # status name detail
  local status="$1" name="$2" detail="${3:-}"
  case "$status" in
    OK) OK=$((OK+1)) ;;
    WARN) WARN=$((WARN+1)) ;;
    FAIL) FAIL=$((FAIL+1)) ;;
  esac
  ROWS+="| $status | $name | ${detail//$'\n'/ } |"$'\n'
}

check_url() { # name url expected_code
  local name="$1" url="$2" want="${3:-200}" code
  code="$(curl -s -o /dev/null -m 5 -w '%{http_code}' "$url" 2>/dev/null || echo 000)"
  if [[ "$code" = "$want" ]]; then
    add OK "$name" "HTTP $code"
  elif [[ "$want" = "200" ]] && [[ "$code" = "503" ]]; then
    add WARN "$name" "HTTP 503 (sem estado simulado ainda? escreva no ternary)"
  else
    add FAIL "$name" "HTTP $code (esperado $want)"
  fi
}

check_proc() { # name pattern
  if pgrep -f "$2" >/dev/null 2>&1; then
    add OK "$1" "$(pgrep -f "$2" | head -1)"
  else
    add WARN "$1" "nenhum processo matching $2"
  fi
}

check_gpu() {
  local line
  line="$(nvidia-smi --query-gpu=memory.used,memory.total,utilization.gpu --format=csv,noheader,nounits 2>/dev/null | head -1)"
  if [[ -z "$line" ]]; then
    add WARN "GPU" "nvidia-smi indisponível"
    return
  fi
  local used total util
  used="$(echo "$line" | cut -d, -f1 | tr -d ' ')"
  total="$(echo "$line" | cut -d, -f2 | tr -d ' ')"
  util="$(echo "$line" | cut -d, -f3 | tr -d ' ')"
  if [[ "${used:-0}" -gt 22000 ]] 2>/dev/null; then
    add WARN "GPU" "usado ${used}/${total} MiB, util ${util}%"
  else
    add OK "GPU" "usado ${used}/${total} MiB, util ${util}%"
  fi
}

check_ram() {
  local avail
  avail="$(awk '/MemAvailable/{print $2}' /proc/meminfo 2>/dev/null | awk '{printf "%.1f", $1/1024/1024}')"
  if [[ -z "$avail" ]]; then
    add WARN "RAM" " não consegui ler MemAvailable"
  elif awk -v a="$avail" 'BEGIN{exit !(a < 5)}'; then
    add WARN "RAM" "disponível ${avail} GB"
  else
    add OK "RAM" "disponível ${avail} GB"
  fi
}

check_disk() {
  local pct
  pct="$(df -P /tmp/omnimind 2>/dev/null | awk 'NR==2 {gsub("%","",$5); print $5}')"
  if [[ -n "$pct" ]] && [[ "$pct" -ge 90 ]] 2>/dev/null; then
    add WARN "disk /tmp/omnimind" "uso ${pct}%"
  else
    add OK "disk /tmp/omnimind" "uso ${pct:-?}%"
  fi
}

check_kernel_ternary() {
  local code body
  code="$(control_curl -o /tmp/omnimind/.audit_kernel_json -m 5 -w '%{http_code}' http://127.0.0.1:$CONTROL_PORT/kernel/ternary 2>/dev/null || echo 000)"
  if [[ "$code" = "200" ]]; then
    add OK "kernel ternary read" "HTTP 200: $(head -c 160 /tmp/omnimind/.audit_kernel_json)"
  elif [[ "$code" = "503" ]]; then
    add WARN "kernel ternary read" "HTTP 503 (sem estado simulado; POST /kernel/ternary/write)"
  else
    add FAIL "kernel ternary read" "HTTP $code"
  fi
  rm -f /tmp/omnimind/.audit_kernel_json
}

check_db_audit() {
  local out rc
  out="$OUT_DIR/kernel_system_${TS}.json"
  if python3 "$ROOT/scripts/audit_kernel_system.py" \
      --gemelo-db "$GEMELO_DB" \
      --machine-db "$MACHINE_DB" \
      --proc-read "$KERNEL_READ" \
      --daemon-bin "$DAEMON_BIN" \
      --json "$out" >"$OUT_DIR/audit_kernel_${TS}.log" 2>&1; then
    add OK "DB/daemon audit" "0 FAIL; json=$out"
  else
    rc=$?
    add FAIL "DB/daemon audit" "exit $rc; ver $OUT_DIR/audit_kernel_${TS}.log"
  fi
}

check_alsa() {
  if [[ ! -e /dev/snd ]]; then
    add WARN "ALSA/sound" "sem /dev/snd (headless esperado); erros ALSA no cliente podem ser de outro ambiente"
  else
    add OK "ALSA/sound" "/dev/snd presente"
  fi
  if pgrep -f 'pipewire|pulseaudio' >/dev/null 2>&1; then
    add OK "audio processes" "pipewire/pulseaudio ativo"
  else
    add OK "audio processes" "nenhum pipewire/pulseaudio"
  fi
}

# Checks (ordem estável)
check_url "Erika server" "http://127.0.0.1:$ERIKA_PORT/health" 200
check_url "Control server" "http://127.0.0.1:$CONTROL_PORT/health" 200
check_proc "Erika 27B server" 'erika_gguf_server.*--port 8098'
check_proc "llama-server" 'llama-server.*18098'
check_proc "Review worker" 'python3 worker.py'
check_proc "Control uvicorn" 'uvicorn server.erika_server:app.*8081'
check_gpu
check_ram
check_disk
check_kernel_ternary
check_db_audit
check_alsa

# Control server machine health (deve ser 0/zero com a faixa de potência)
mcode="$(control_curl -o /tmp/omnimind/.audit_machine_json -m 5 -w '%{http_code}' http://127.0.0.1:$CONTROL_PORT/machine/ternary 2>/dev/null || echo 000)"
if [[ "$mcode" = "200" ]]; then
  mhealth="$(python3 -c "import json; d=json.load(open('/tmp/omnimind/.audit_machine_json')); s=d.get('state',{}); print(s.get('health','?'))" 2>/dev/null || echo '?')"
  if [[ "$mhealth" = "0" ]] || [[ "$mhealth" = "1" ]]; then
    add OK "machine ternary" "health=$mhealth (zero/pos; power com tolerância)"
  elif [[ "$mhealth" = "-1" ]]; then
    add WARN "machine ternary" "health=neg (revisar limites/telemetria)"
  else
    add WARN "machine ternary" "health=$mhealth"
  fi
else
  add FAIL "machine ternary" "HTTP $mcode"
fi
rm -f /tmp/omnimind/.audit_machine_json

# Read-only knowledge API: catalog (HF) + local search smoke (no network needed)
kcode="$(control_curl -m 10 -o /tmp/omnimind/.audit_knowledge_json -w '%{http_code}' "http://127.0.0.1:$CONTROL_PORT/knowledge/catalog?limit=1" 2>/dev/null || echo 000)"
if [[ "$kcode" = "200" ]]; then
  kotot="$(python3 -c "import json; d=json.load(open('/tmp/omnimind/.audit_knowledge_json')); print(d.get('total','?'))" 2>/dev/null || echo '?')"
  kro="$(python3 -c "import json; d=json.load(open('/tmp/omnimind/.audit_knowledge_json')); print(d.get('read_only'))" 2>/dev/null || echo '?')"
  if [[ "$kro" = "True" ]]; then
    add OK "knowledge catalog" "total=$kotot read_only=true"
  else
    add WARN "knowledge catalog" "read_only=$kro total=$kotot"
  fi
elif [[ "$kcode" = "000" ]] || [[ "$kcode" = "502" ]] || [[ "$kcode" = "504" ]]; then
  add WARN "knowledge catalog" "HTTP $kcode (HF/network/token indisponível; modo local continua)"
else
  add FAIL "knowledge catalog" "HTTP $kcode"
fi
rm -f /tmp/omnimind/.audit_knowledge_json

klocal_code="$(control_curl -s -m 20 -o /tmp/omnimind/.audit_knowledge_local_json -w '%{http_code}' \
  -X POST -H 'content-type: application/json' \
  --data '{"query":"M1c","mode":"local","roots":["/content/omnimind-native/docs"],"k":3}' \
  http://127.0.0.1:$CONTROL_PORT/knowledge/search 2>/dev/null || echo 000)"
if [[ "$klocal_code" = "200" ]]; then
  khits="$(python3 -c "import json; d=json.load(open('/tmp/omnimind/.audit_knowledge_local_json')); print(d.get('hit_count','?'))" 2>/dev/null || echo '?')"
  kro2="$(python3 -c "import json; d=json.load(open('/tmp/omnimind/.audit_knowledge_local_json')); print(d.get('read_only'))" 2>/dev/null || echo '?')"
  if [[ "$khits" != "0" ]] && [[ "$kro2" = "True" ]]; then
    add OK "knowledge local search" "hits=$khits read_only=true"
  else
    add WARN "knowledge local search" "hits=$khits read_only=$kro2"
  fi
else
  add WARN "knowledge local search" "HTTP $klocal_code"
fi
rm -f /tmp/omnimind/.audit_knowledge_local_json

{
  echo "# Runtime audit Erika — $TS"
  echo
  echo "- host: $(hostname 2>/dev/null || echo unknown)"
  echo "- native: $(git -C "$ROOT" rev-parse --short HEAD 2>/dev/null || echo unknown)"
  echo "- erika: http://127.0.0.1:$ERIKA_PORT  control: http://127.0.0.1:$CONTROL_PORT  llama: $LLAMA_PORT"
  echo "- gemelo_db: $GEMELO_DB"
  echo "- machine_db: $MACHINE_DB"
  echo "- kernel_read: $KERNEL_READ"
  echo
  echo "| Status | Check | Detail |"
  echo "|---|---|---|"
  printf '%s' "$ROWS"
  echo
  echo "Resumo: OK=$OK WARN=$WARN FAIL=$FAIL"
  echo
  echo "Nota: /dev/snd ausente é esperado em VM headless; ALSA 'cannot get card index 0' pode vir do cliente/TUI, não deste shell."
} > "$MD"

cat "$MD"
echo
echo "Auditoria: $MD"
echo "JSON: $JSON"
if [[ "$FAIL" -gt 0 ]]; then exit 1; fi
exit 0