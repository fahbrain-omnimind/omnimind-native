#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
#
# Supervisor de processos do runtime omnimind — substitui systemd onde ele não
# existe (container/Colab/QEMU guest). Mantém PID files e logs em
# $RUN_ROOT/<run_id>/ e nunca inicia serviço sem fonte/binário.
#
# Uso:
#   omnimind_vm_supervisor.sh start   [serviço|all]
#   omnimind_vm_supervisor.sh stop    [serviço|all]
#   omnimind_vm_supervisor.sh restart [serviço|all]
#   omnimind_vm_supervisor.sh status  [serviço|all] [--json]
#   omnimind_vm_supervisor.sh logs    [serviço|all] [--lines N] [--follow]
#   omnimind_vm_supervisor.sh aggregate
#   omnimind_vm_supervisor.sh validate [--json] [--strict]
#
# Códigos de saída: 0 ok; 2 uso/serviço desconhecido; 3 ausente (sem fonte ou
# sem binário); 4 falha ao iniciar/parar. Em "all", ausência não é falha.

set -Eeuo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
ROOT="${OMNIMIND_ROOT:-$(cd -- "$SCRIPT_DIR/.." && pwd)}"
RUN_ROOT="${OMNIMIND_RUN_ROOT:-$HOME/.local/share/omnimind/run}"
PYTHON="${OMNIMIND_PYTHON:-python3}"
MANIFEST_PY="$SCRIPT_DIR/omnimind_runtime_manifest.py"
AGG_PY="$SCRIPT_DIR/omnimind_metrics_aggregate.py"
START_TIMEOUT="${OMNIMIND_START_TIMEOUT:-10}"
STOP_TIMEOUT="${OMNIMIND_STOP_TIMEOUT:-10}"
LOCK_WAIT="${OMNIMIND_LOCK_WAIT:-20}"
STALE_AFTER="${OMNIMIND_STALE_AFTER:-30}"
DEFAULT_LOG_LINES="${OMNIMIND_LOG_LINES:-80}"
LOG_MAX_BYTES="${OMNIMIND_LOG_MAX_BYTES:-5242880}"

R_RUN_ID="" R_CRATE="" R_SERVICE="" R_KIND="" R_STATUS=""
R_BINARY="" R_SOURCE="" R_DB="" R_METRICS="" R_ARGS=""

usage() {
    cat <<'EOF'
omnimind_vm_supervisor.sh — supervisor sem systemd do runtime omnimind

Uso:
  omnimind_vm_supervisor.sh start   [serviço|all]
  omnimind_vm_supervisor.sh stop    [serviço|all]
  omnimind_vm_supervisor.sh restart [serviço|all]
  omnimind_vm_supervisor.sh status  [serviço|all] [--json]
  omnimind_vm_supervisor.sh logs    [serviço|all] [--lines N] [--follow]
  omnimind_vm_supervisor.sh aggregate
  omnimind_vm_supervisor.sh validate [--json] [--strict]

Serviço aceita run_id (integration-loop), nome do serviço
(omnimind-integration-loop-service) ou nome do crate.

Layout por serviço: $RUN_ROOT/<run_id>/{service.pid,service.log,state.sqlite,metrics.json}

Ambiente:
  OMNIMIND_ROOT          raiz do workspace (default: pai deste script)
  OMNIMIND_RUN_ROOT      default ~/.local/share/omnimind/run
  OMNIMIND_BIN_DIR       diretório de binários (prioridade máxima)
  OMNIMIND_TARGET_DIR    target do cargo (busca release/ e debug/)
  OMNIMIND_START_TIMEOUT default 10s
  OMNIMIND_STOP_TIMEOUT  default 10s
  OMNIMIND_STALE_AFTER   default 30s (frescor de metrics.json)
  OMNIMIND_LOG_LINES     default 80

Códigos: 0 ok | 2 uso/serviço desconhecido | 3 ausente | 4 falha.
Nada aqui chama systemctl; systemd não é assumido em container/Colab.
EOF
}

die() { printf 'erro: %s\n' "$*" >&2; exit 2; }
now_iso() { date -u +%Y-%m-%dT%H:%M:%SZ; }

note() {
    printf '%s\n' "$*"
    mkdir -p "$RUN_ROOT"
    printf '[%s] %s\n' "$(now_iso)" "$*" >> "$RUN_ROOT/supervisor.log"
}

record_event() {
    local dir="$1" msg="$2"
    if [[ -d "$dir" ]]; then
        printf '[%s] %s\n' "$(now_iso)" "$msg" >> "$dir/supervisor.log"
    fi
}

manifest_rows() {
    "$PYTHON" "$MANIFEST_PY" --root "$ROOT" list
}

parse_row() {
    IFS=$'\t' read -r R_RUN_ID R_CRATE R_SERVICE R_KIND R_STATUS \
        R_BINARY R_SOURCE R_DB R_METRICS R_ARGS <<< "$1"
    # '-' é o sentinela de null do modo TSV (ver omnimind_runtime_manifest.py).
    case "$R_RUN_ID" in -) R_RUN_ID="" ;; esac
    case "$R_SERVICE" in -) R_SERVICE="" ;; esac
    case "$R_BINARY" in -) R_BINARY="" ;; esac
    case "$R_SOURCE" in -) R_SOURCE="" ;; esac
    case "$R_DB" in -) R_DB="" ;; esac
    case "$R_METRICS" in -) R_METRICS="" ;; esac
    case "$R_ARGS" in -) R_ARGS="" ;; esac
    return 0
}

select_rows() {
    local target="$1" rows line match=""
    if ! rows="$(manifest_rows)"; then
        return 2
    fi
    if [[ "$target" == "all" ]]; then
        printf '%s\n' "$rows"
        return 0
    fi
    while IFS= read -r line; do
        [[ -z "$line" ]] && continue
        parse_row "$line"
        if [[ "$R_RUN_ID" == "$target" || "$R_SERVICE" == "$target" || "$R_CRATE" == "$target" ]]; then
            match+="$line"$'\n'
        fi
    done <<< "$rows"
    if [[ -z "$match" ]]; then
        printf 'serviço desconhecido: %s\n' "$target" >&2
        return 2
    fi
    printf '%s' "$match"
}

pid_alive() {
    local pid="${1:-0}"
    [[ "$pid" =~ ^[0-9]+$ ]] || return 1
    kill -0 "$pid" 2>/dev/null || return 1
    if [[ -r "/proc/$pid/stat" ]]; then
        # O campo state é o 3º campo, mas o comm (entre parênteses) pode conter
        # espaços/parenteses; removemos até o último ") " para ler o state real.
        local state
        state="$(sed 's/.*) //' "/proc/$pid/stat" 2>/dev/null | awk '{print $1}')"
        [[ "$state" == "Z" ]] && return 1
    fi
    return 0
}

read_pid() {
    local file="$1" raw
    [[ -f "$file" ]] || return 1
    raw="$(tr -d '[:space:]' < "$file" 2>/dev/null || true)"
    [[ "$raw" =~ ^[0-9]+$ ]] || return 1
    printf '%s\n' "$raw"
}

find_service_pid() {
    # Recupera o PID pelo cmdline quando o pid file sumiu (limpeza externa do
    # run dir, crash do supervisor). Só casa binário E --state-dir exatos,
    # e ignora zombies (eles ainda têm /proc/<pid>/cmdline, mas não são vivos).
    local binary="$1" dir="$2" entry pid i found
    local -a argv=()
    for entry in /proc/[0-9]*/cmdline; do
        [[ -r "$entry" ]] || continue
        pid="${entry#/proc/}"
        pid="${pid%/cmdline}"
        [[ "$pid" =~ ^[0-9]+$ ]] || continue
        pid_alive "$pid" || continue
        # argv NUL-separated: delimita --state-dir exatamente, para não casar
        # /run/shadow com /run/shadow2 nem aceitar o dir como substring.
        if ! mapfile -d '' -t argv < "$entry" 2>/dev/null; then
            continue
        fi
        (( ${#argv[@]} >= 2 )) || continue
        [[ "${argv[0]##*/}" == "$binary" ]] || continue
        found=0
        for ((i = 1; i < ${#argv[@]} - 1; i++)); do
            if [[ "${argv[i]}" == "--state-dir" && "${argv[i + 1]}" == "$dir" ]]; then
                found=1
                break
            fi
        done
        if (( ! found )); then
            # Forma --state-dir=<dir> (equivalente, com um único token).
            for arg in "${argv[@]}"; do
                if [[ "$arg" == "--state-dir=$dir" ]]; then
                    found=1
                    break
                fi
            done
        fi
        (( found )) || continue
        printf '%s\n' "$pid"
        return 0
    done
    return 1
}

find_binary() {
    local name="$1" cand
    [[ -n "$name" ]] || return 1
    local -a candidates=()
    [[ -n "${OMNIMIND_BIN_DIR:-}" ]] && candidates+=("$OMNIMIND_BIN_DIR/$name")
    if [[ -n "${OMNIMIND_TARGET_DIR:-}" ]]; then
        candidates+=("$OMNIMIND_TARGET_DIR/release/$name" "$OMNIMIND_TARGET_DIR/debug/$name")
    fi
    candidates+=("$ROOT/target/release/$name" "$ROOT/target/debug/$name")
    for cand in "${candidates[@]}"; do
        if [[ -f "$cand" && -x "$cand" ]]; then
            printf '%s\n' "$cand"
            return 0
        fi
    done
    if command -v "$name" >/dev/null 2>&1; then
        command -v "$name"
        return 0
    fi
    return 1
}

rotate_log() {
    local file="$1"
    [[ -f "$file" ]] || return 0
    local size
    size="$(stat -c %s "$file" 2>/dev/null || echo 0)"
    if (( size > LOG_MAX_BYTES )); then
        mv -f "$file" "$file.1"
    fi
}

start_one() {
    local line="$1" dir pid log_file metrics_file start_epoch waited limit rc=0 recovered=""
    parse_row "$line"

    if [[ "$R_KIND" == "binding" || "$R_STATUS" == "not_applicable" ]]; then
        note "SKIP $R_CRATE: not_applicable ($R_KIND; sem serviço de longa duração)"
        return 0
    fi
    if [[ -z "$R_RUN_ID" ]]; then
        note "SKIP $R_CRATE: sem run_id no manifesto"
        return 0
    fi

    dir="$RUN_ROOT/$R_RUN_ID"
    log_file="$dir/service.log"
    metrics_file="$dir/metrics.json"

    local bin_path=""
    if ! bin_path="$(find_binary "$R_BINARY")"; then
        if [[ ! -f "$ROOT/$R_SOURCE" ]]; then
            note "ABSENT $R_RUN_ID: sem fonte ($R_SOURCE) e sem binário '$R_BINARY' (manifest status=$R_STATUS)"
            return 3
        fi
        note "ABSENT $R_RUN_ID: fonte presente, binário '$R_BINARY' não compilado"
        note "  compile: CARGO_TARGET_DIR=${OMNIMIND_TARGET_DIR:-$ROOT/target} cargo build --release -p $R_CRATE --bin $R_BINARY"
        return 3
    fi

    mkdir -p "$dir"
    if pid="$(read_pid "$dir/service.pid")" && pid_alive "$pid"; then
        local live_cmd=""
        if [[ -r "/proc/$pid/cmdline" ]]; then
            live_cmd="$(tr '\0' ' ' < "/proc/$pid/cmdline" 2>/dev/null || true)"
        fi
        if [[ -z "$live_cmd" || "$live_cmd" == *"$R_BINARY"* ]]; then
            note "RUNNING $R_RUN_ID: pid $pid já ativo (nada a fazer)"
            return 0
        fi
        note "STALE $R_RUN_ID: pid $pid não é '$R_BINARY' (cmdline='$live_cmd'); removendo pid file"
        record_event "$dir" "stale pid=$pid cmdline='$live_cmd'"
    fi
    rm -f "$dir/service.pid"
    if recovered="$(find_service_pid "$R_BINARY" "$dir")"; then
        printf '%s\n' "$recovered" > "$dir/service.pid"
        note "RUNNING $R_RUN_ID: pid $recovered recuperado de /proc (pid file ausente)"
        return 0
    fi

    rotate_log "$log_file"
    printf '\n=== %s start %s (%s) ===\n' "$(now_iso)" "$R_SERVICE" "$bin_path" >> "$log_file"

    start_epoch="$(date +%s)"
    local -a launcher=()
    # setsid: o daemon vira líder da própria sessão e sobrevive ao término da
    # sessão/grupo de quem chamou o supervisor (terminal, CI, tarefa do agente).
    if command -v setsid >/dev/null 2>&1; then
        launcher+=(setsid)
    fi
    if command -v nohup >/dev/null 2>&1; then
        launcher+=(nohup)
    fi

    (
        cd "$ROOT" || exit 1
        # R_ARGS já vem expandido do manifesto (`omnimind_runtime_manifest.py
        # list` aplica expand_runtime_expr em service_args): sem shell no exec,
        # `~` e ${VAR:-default} chegam já resolvidos ao binário.
        exec "${launcher[@]}" "$bin_path" $R_ARGS --state-dir "$dir"
    ) 9>&- </dev/null >>"$log_file" 2>&1 &
    pid=$!
    printf '%s\n' "$pid" > "$dir/service.pid.tmp"
    mv -f "$dir/service.pid.tmp" "$dir/service.pid"

    note "START $R_RUN_ID: pid=$pid bin=$bin_path state=$dir"
    record_event "$dir" "start pid=$pid bin=$bin_path args='$R_ARGS'"

    waited=0
    limit=$((START_TIMEOUT * 10))
    while (( waited < limit )); do
        pid_alive "$pid" || break
        if [[ -f "$metrics_file" ]] && (( $(stat -c %Y "$metrics_file" 2>/dev/null || echo 0) >= start_epoch )); then
            break
        fi
        sleep 0.1
        waited=$((waited + 1))
    done

    if ! pid_alive "$pid"; then
        wait "$pid" 2>/dev/null || rc=$?
        rm -f "$dir/service.pid"
        note "FAILED $R_RUN_ID: processo morreu no startup (exit=$rc); últimas linhas do log:"
        tail -n 20 "$log_file" 2>/dev/null || true
        record_event "$dir" "start failed exit=$rc"
        return 4
    fi

    local metrics_state="pending"
    if [[ -f "$metrics_file" ]] && (( $(stat -c %Y "$metrics_file" 2>/dev/null || echo 0) >= start_epoch )); then
        metrics_state="ok"
    fi
    note "STARTED $R_RUN_ID: pid=$pid metrics=$metrics_state"
    record_event "$dir" "started pid=$pid metrics=$metrics_state"
    return 0
}

stop_one() {
    local line="$1" dir pid waited limit cmdline recovered=""
    parse_row "$line"

    if [[ "$R_KIND" == "binding" || "$R_STATUS" == "not_applicable" ]]; then
        note "SKIP $R_CRATE: not_applicable"
        return 0
    fi
    [[ -n "$R_RUN_ID" ]] || return 0

    dir="$RUN_ROOT/$R_RUN_ID"
    pid="$(read_pid "$dir/service.pid" || true)"
    if [[ -z "$pid" ]] || ! pid_alive "$pid"; then
        rm -f "$dir/service.pid"
        if recovered="$(find_service_pid "$R_BINARY" "$dir")"; then
            pid="$recovered"
            printf '%s\n' "$pid" > "$dir/service.pid"
            note "RECOVERED $R_RUN_ID: pid $pid encontrado em /proc (pid file ausente/obsoleto)"
        else
            note "STOPPED $R_RUN_ID: sem pid ativo"
            return 0
        fi
    fi

    if [[ -r "/proc/$pid/cmdline" ]]; then
        cmdline="$(tr '\0' ' ' < "/proc/$pid/cmdline" 2>/dev/null || true)"
        if [[ "$cmdline" != *"$R_BINARY"* ]]; then
            if recovered="$(find_service_pid "$R_BINARY" "$dir")" && [[ "$recovered" != "$pid" ]]; then
                note "RECOVERED $R_RUN_ID: pid file apontava $pid; processo real=$recovered"
                pid="$recovered"
                printf '%s\n' "$pid" > "$dir/service.pid"
            else
                note "FAILED $R_RUN_ID: pid $pid não parece ser '$R_BINARY' (cmdline='$cmdline'); recusando matar"
                return 4
            fi
        fi
    fi

    note "STOP $R_RUN_ID: pid=$pid SIGTERM (grace ${STOP_TIMEOUT}s)"
    kill -TERM "$pid" 2>/dev/null || true
    waited=0
    limit=$((STOP_TIMEOUT * 10))
    while pid_alive "$pid" && (( waited < limit )); do
        sleep 0.1
        waited=$((waited + 1))
    done
    if pid_alive "$pid"; then
        note "KILL $R_RUN_ID: pid=$pid não saiu em ${STOP_TIMEOUT}s; SIGKILL"
        kill -KILL "$pid" 2>/dev/null || true
        sleep 0.2
    fi
    wait "$pid" 2>/dev/null || true
    rm -f "$dir/service.pid"
    note "STOPPED $R_RUN_ID: pid=$pid"
    record_event "$dir" "stopped pid=$pid"
    return 0
}

restart_one() {
    local line="$1" rc=0
    stop_one "$line" || rc=$?
    (( rc == 0 )) || return "$rc"
    start_one "$line"
}

apply_all() {
    local action="$1" target="$2" rows line rc=0
    local total=0 absent=0 failed=0
    if ! rows="$(select_rows "$target")"; then
        return 2
    fi
    while IFS= read -r line; do
        [[ -z "$line" ]] && continue
        total=$((total + 1))
        rc=0
        case "$action" in
            start)   start_one "$line"   || rc=$? ;;
            stop)    stop_one "$line"    || rc=$? ;;
            restart) restart_one "$line" || rc=$? ;;
            *) die "ação inválida: $action" ;;
        esac
        case "$rc" in
            0) ;;
            3) absent=$((absent + 1)) ;;
            *) failed=$((failed + 1)) ;;
        esac
    done <<< "$rows"

    note "SUMMARY $action: total=$total absent=$absent failed=$failed"
    if (( failed > 0 )); then
        return 4
    fi
    if [[ "$target" != "all" ]] && (( absent > 0 )); then
        return 3
    fi
    return 0
}

acquire_lock() {
    mkdir -p "$RUN_ROOT"
    exec 9>"$RUN_ROOT/.supervisor.lock"
    if command -v flock >/dev/null 2>&1; then
        flock -w "$LOCK_WAIT" 9 || die "lock do supervisor ocupado por mais de ${LOCK_WAIT}s"
    fi
}

status_cmd() {
    local target="$1" json="$2" rows line
    local -a args=(--root "$ROOT" --run-root "$RUN_ROOT" --no-write --stale-after "$STALE_AFTER")
    if [[ "$json" == "1" ]]; then
        args+=(--format json --pretty)
    else
        args+=(--format table)
    fi

    if [[ "$target" == "all" ]]; then
        "$PYTHON" "$AGG_PY" "${args[@]}"
        return 0
    fi

    if ! rows="$(select_rows "$target")"; then
        return 2
    fi
    line="${rows%%$'\n'*}"
    parse_row "$line"
    if [[ -z "$R_RUN_ID" ]]; then
        if [[ "$json" == "1" ]]; then
            printf '{"run_id":null,"crate":"%s","kind":"%s","status":"not_applicable","reason":"%s"}\n' \
                "$R_CRATE" "$R_KIND" "$R_STATUS"
        else
            printf '%s: not_applicable (%s; sem serviço de longa duração)\n' "$R_CRATE" "$R_KIND"
        fi
        return 0
    fi
    args+=(--only "$R_RUN_ID")
    "$PYTHON" "$AGG_PY" "${args[@]}"
}

logs_cmd() {
    local target="$1" lines="$2" follow="$3" rows line dir file found=0
    if ! rows="$(select_rows "$target")"; then
        return 2
    fi
    if [[ "$follow" == "1" && "$target" == "all" ]]; then
        die "--follow só é suportado para um serviço por vez"
    fi
    while IFS= read -r line; do
        [[ -z "$line" ]] && continue
        parse_row "$line"
        if [[ -z "$R_RUN_ID" ]]; then
            printf '== %s: not_applicable ==\n' "$R_CRATE"
            continue
        fi
        dir="$RUN_ROOT/$R_RUN_ID"
        file="$dir/service.log"
        printf '== %s (%s) — %s ==\n' "$R_RUN_ID" "$R_SERVICE" "$file"
        if [[ -f "$file" ]]; then
            found=1
            if [[ "$follow" == "1" ]]; then
                tail -n "$lines" -f "$file"
            else
                tail -n "$lines" "$file"
            fi
        else
            printf '(sem service.log em %s)\n' "$dir"
            if [[ -f "$dir/supervisor.log" ]]; then
                tail -n "$lines" "$dir/supervisor.log"
            fi
        fi
    done <<< "$rows"
    (( found == 1 || follow == 1 )) || true
    return 0
}

aggregate_cmd() {
    "$PYTHON" "$AGG_PY" --root "$ROOT" --run-root "$RUN_ROOT" \
        --stale-after "$STALE_AFTER" --format table
}

main() {
    local cmd="${1:-}"
    [[ -n "$cmd" ]] || { usage >&2; exit 2; }
    case "$cmd" in
        -h|--help|help)
            usage
            exit 0
            ;;
        start|stop|restart)
            local target="${2:-all}"
            [[ $# -le 2 ]] || die "argumentos extras para $cmd"
            if [[ "$cmd" == "restart" ]]; then
                acquire_lock
                apply_all restart "$target"
            elif [[ "$cmd" == "start" ]]; then
                acquire_lock
                apply_all start "$target"
            else
                acquire_lock
                apply_all stop "$target"
            fi
            ;;
        status)
            local target="all" json=0
            shift
            while [[ $# -gt 0 ]]; do
                case "$1" in
                    --json) json=1 ;;
                    -h|--help) usage; exit 0 ;;
                    -*) die "opção desconhecida: $1" ;;
                    *) target="$1" ;;
                esac
                shift
            done
            status_cmd "$target" "$json"
            ;;
        logs)
            local target="all" lines="$DEFAULT_LOG_LINES" follow=0
            shift
            while [[ $# -gt 0 ]]; do
                case "$1" in
                    --lines)
                        [[ $# -ge 2 ]] || die "--lines exige um número"
                        lines="$2"
                        shift
                        ;;
                    --follow|-f) follow=1 ;;
                    -h|--help) usage; exit 0 ;;
                    -*) die "opção desconhecida: $1" ;;
                    *) target="$1" ;;
                esac
                shift
            done
            [[ "$lines" =~ ^[0-9]+$ ]] || die "--lines inválido: $lines"
            logs_cmd "$target" "$lines" "$follow"
            ;;
        aggregate)
            aggregate_cmd
            ;;
        validate)
            shift
            exec "$PYTHON" "$MANIFEST_PY" --root "$ROOT" validate "$@"
            ;;
        *)
            die "comando desconhecido: $cmd (use --help)"
            ;;
    esac
}

main "$@"
