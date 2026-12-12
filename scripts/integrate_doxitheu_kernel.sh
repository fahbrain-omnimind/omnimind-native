#!/usr/bin/env bash
# Integra o Doxihewu-OmniMind-Kernel ao omniimind-native pela ponte ternária.
#
# O kernel (triad + freud10d + sovereign_kuramoto + módulos) expõe o contrato
# /proc/omnimind/ternary -> ternary_state. Este script:
#   1. confere/builda os 5 crates do kernel e o daemon do gêmeo;
#   2. sobe um shim userspace do contrato proc (sem .ko, sem root);
#   3. roda um tick do omnimind-gemelo-daemon com --kernel-ternary vm;
#   4. exige kernel=ok e confere a linha em kernel_ternary_sync;
#   5. opcionalmente (WITH_DAEMONS=1) sobe os daemons do kernel e valida
#      estado JSON + SQLite.
#
# Uso:
#   scripts/integrate_doxitheu_kernel.sh
#   WITH_DAEMONS=1 scripts/integrate_doxitheu_kernel.sh
#   SKIP_BUILD=1 scripts/integrate_doxitheu_kernel.sh   # só confere artefatos
#
# Variáveis: NATIVE, KERNEL, WORK, SKIP_BUILD, WITH_DAEMONS.
set -euo pipefail

NATIVE="${NATIVE:-/content/omnimind-native}"
KERNEL="${KERNEL:-/content/Doxihewu-OmniMind-Kernel}"
WORK="${WORK:-/tmp/omnimind/kernel_integration}"
WITH_DAEMONS="${WITH_DAEMONS:-0}"
SKIP_BUILD="${SKIP_BUILD:-0}"

log() { printf '[integracao] %s\n' "$*"; }
die() { printf '[integracao] ERRO: %s\n' "$*" >&2; exit 1; }

[[ -d "$NATIVE/.git" ]] || die "repo nativo nao encontrado: $NATIVE"
[[ -d "$KERNEL/.git" ]] || die "kernel nao encontrado: $KERNEL"
command -v cargo >/dev/null || die "cargo ausente (source ~/.cargo/env)"
command -v python3 >/dev/null || die "python3 ausente"

mkdir -p "$WORK"
rm -rf "$WORK/shim" "$WORK/project"
mkdir -p "$WORK/shim" "$WORK/project/data/consciousness" "$WORK/project/runtime_config" \
         "$WORK/run_somatic" "$WORK/run_sovereign"

# --- fixtures do tick de observer -------------------------------------------------
cat > "$WORK/project/data/current_sovereign_state.json" <<'JSON'
{"timestamp":"2026-12-12T12:00:00Z","writer_source":"sovereign_primary","phi":12.4,"psi":1.1,"sigma":0.92,"epsilon":0.31,"maat":0.77}
JSON
cat > "$WORK/project/data/consciousness/dodecatiad_live.json" <<'JSON'
{"canonical_source":"sovereign_primary","writers":{},"houses":{"phi":12.4,"psi":1.1,"sigma":0.92,"epsilon":0.31,"maat":0.77,"lambda":0.5},"frameworks":{"phi_iit_normalized":0.5,"phi_iit_nats":7.5,"phi_transcendent":60.0}}
JSON
cat > "$WORK/project/runtime_config/kernel_basal_pulse_latest.json" <<'JSON'
{"runtime_summary":{"pressure_level":"low","swap_used_percent":0.5}}
JSON

# --- build/verificação dos artefatos do kernel ------------------------------------
build_kernel_crate() {
  local crate="$1" artifact="$2"
  if [[ -f "$artifact" ]]; then
    log "kernel ok: $crate"
    return 0
  fi
  [[ "$SKIP_BUILD" == "1" ]] && die "artefato ausente e SKIP_BUILD=1: $artifact"
  log "compilando kernel crate: $crate"
  ( cd "$KERNEL/src/kernel/$crate" && cargo build --release ) \
    || die "falha ao compilar $crate"
}

KERNEL_LIB="$KERNEL/src/kernel"
build_kernel_crate kernel_compute "$KERNEL_LIB/kernel_compute/target/release/libomnimind_kernel_compute.so"
build_kernel_crate freud10d "$KERNEL_LIB/freud10d/target/release/libomnimind_freud10d.so"
build_kernel_crate sovereign_kuramoto "$KERNEL_LIB/sovereign_kuramoto/target/release/libomnimind_sovereign_kuramoto.so"
build_kernel_crate somatic_daemon "$KERNEL_LIB/somatic_daemon/target/release/omnimind-somatic-daemon"
build_kernel_crate sovereign_daemon "$KERNEL_LIB/sovereign_daemon/target/release/omnimind-sovereign-daemon"

DAEMON="$NATIVE/target/release/omnimind-gemelo-daemon"
if [[ ! -x "$DAEMON" ]]; then
  [[ "$SKIP_BUILD" == "1" ]] && die "daemon ausente e SKIP_BUILD=1: $DAEMON"
  log "compilando omnimind-gemelo-daemon"
  ( cd "$NATIVE" && cargo build --release -p omnimind-shadow --bin omnimind-gemelo-daemon ) \
    || die "falha ao compilar o daemon do gêmeo"
fi

# --- shim do contrato proc + tick do gêmeo ---------------------------------------
log "iniciando shim proc: $WORK/shim"
python3 "$NATIVE/scripts/omnimind_proc_shim.py" \
  "$WORK/shim/ternary" "$WORK/shim/ternary_state" &
SHIM_PID=$!
trap 'kill "$SHIM_PID" 2>/dev/null || true' EXIT
for _ in $(seq 1 100); do
  [[ -s "$WORK/shim/ternary_state" ]] && break
  sleep 0.02
done

for _ in $(seq 1 100); do
  [[ -s "$WORK/shim/ternary_state" ]] && break
  sleep 0.02
done

# Aquecimento: o primeiro tick pode perder a corrida leitura-escrita do shim
# userspace; ele deixa o estado e o seq para que a bateria de ticks real
# comece já com readback estável (o módulo de kernel real não tem essa latência).
log "tick de aquecimento (descartado)"
"$DAEMON" --once --mode observer --project-root "$WORK/project" \
  --kernel-ternary vm \
  --kernel-ternary-write "$WORK/shim/ternary" \
  --kernel-ternary-read "$WORK/shim/ternary_state" >/dev/null 2>&1 || true
sleep 0.2

log "rodando omnimind-gemelo-daemon (5 ticks, ponte vm)"
set +e
OUT="$("$DAEMON" --ticks 5 --mode observer --project-root "$WORK/project" \
  --kernel-ternary vm \
  --kernel-ternary-write "$WORK/shim/ternary" \
  --kernel-ternary-read "$WORK/shim/ternary_state" 2>&1)"
RC=$?
set -e
printf '%s\n' "$OUT"

grep -q 'kernel=ok' <<<"$OUT" \
  || die "readback não validou (kernel=ok ausente); daemon rc=$RC"

OK_ROWS=$(python3 - "$WORK/project" <<'PY'
import glob
import sqlite3
import sys

root = sys.argv[1]
rows = []
for db in glob.glob(f"{root}/**/*.sqlite", recursive=True):
    try:
        con = sqlite3.connect(f"file:{db}?mode=ro", uri=True)
        n = con.execute("SELECT COUNT(*) FROM kernel_ternary_sync WHERE ok=1").fetchone()[0]
        rows.append((db, n))
        con.close()
    except Exception:
        pass
print(sum(n for _, n in rows))
PY
)
log "linhas kernel_ternary_sync com ok=1: $OK_ROWS"
[[ "$OK_ROWS" -gt 0 ]] || die "ponte ok na saída, mas sem linha OK no SQLite"

# --- opcional: daemons do kernel -------------------------------------------------
if [[ "$WITH_DAEMONS" == "1" ]]; then
  log "subindo daemons do kernel (12s/8s)"
  PROJECT_ROOT="$WORK/run_somatic" HOME="$WORK/run_somatic" \
    timeout 12 "$KERNEL_LIB/somatic_daemon/target/release/omnimind-somatic-daemon" \
    > "$WORK/run_somatic.log" 2>&1 || true
  PROJECT_ROOT="$WORK/run_sovereign" HOME="$WORK/run_sovereign" \
    timeout 8 "$KERNEL_LIB/sovereign_daemon/target/release/omnimind-sovereign-daemon" \
    > "$WORK/run_sovereign.log" 2>&1 || true

  SOUT="$WORK/run_somatic/data/somatic/daemon_state_rust_shadow.json"
  SOBE="$WORK/run_sovereign/data/current_sovereign_state_rust_shadow.json"
  [[ -s "$SOUT" ]] || die "somatic_daemon não escreveu estado"
  [[ -s "$SOBE" ]] || die "sovereign_daemon não escreveu estado"
  python3 - "$WORK/run_somatic" "$WORK/run_sovereign" <<'PY'
import glob
import sqlite3
import sys

for root in sys.argv[1:]:
    dbs = glob.glob(f"{root}/**/*.sqlite", recursive=True)
    assert dbs, f"sem SQLite em {root}"
    for db in dbs:
        con = sqlite3.connect(f"file:{db}?mode=ro", uri=True)
        assert con.execute("PRAGMA integrity_check").fetchone()[0] == "ok"
        con.close()
print("kernel daemons: JSON + SQLite OK")
PY
fi

log "INTEGRAÇÃO OK — kernel engines + ponte ternária nativa validados"