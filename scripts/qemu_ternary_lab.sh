#!/usr/bin/env bash
# SPDX-License-Identifier: CC-BY-NC-ND-4.0
# Laboratório QEMU (TCG, sem /dev/kvm) para o shim ternário OmniMind.
#
# Uso:
#   scripts/qemu_ternary_lab.sh                # build + boot + smoke test
#   scripts/qemu_ternary_lab.sh build          # só prepara initramfs/.ko
#   scripts/qemu_ternary_lab.sh boot           # só boota (usa artefatos existentes)
#   scripts/qemu_ternary_lab.sh interactive    # boota e abre shell no guest
#
# Variáveis:
#   KERNEL   imagem do kernel (default: /boot/vmlinuz-6.8.0-155-generic)
#   KDIR     headers do mesmo kernel (default: /lib/modules/6.8.0-155-generic/build)
#   WORK     diretório de artefatos (default: /tmp/opencode/qemu_ternary_lab)
#   WITH_MODULE=0  não embute o .ko (testa somente /proc,/dev montados)

set -euo pipefail

MODE="${1:-full}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
KERNEL="${KERNEL:-/boot/vmlinuz-6.8.0-155-generic}"
KDIR="${KDIR:-/lib/modules/6.8.0-155-generic/build}"
WORK="${WORK:-/tmp/opencode/qemu_ternary_lab}"
WITH_MODULE="${WITH_MODULE:-1}"
WITH_DAEMON="${WITH_DAEMON:-1}"
KO="$ROOT/kernel_module/omnimind_ternary.ko"
DAEMON_BIN="$ROOT/target/release/omnimind-gemelo-daemon"
DAEMON_BIN_STATIC="$ROOT/target/x86_64-unknown-linux-gnu/release/omnimind-gemelo-daemon"
INITRAMFS="$WORK/initramfs.cpio.gz"
LOG="$WORK/boot.log"
MARKER="OMNIMIND_QEMU_TERNARY_OK"
DAEMON_MARKER="OMNIMIND_QEMU_TERNARY_DAEMON_OK"

log() { printf '[qemu-lab] %s\n' "$*" >&2; }

build_module() {
  if [[ "$WITH_MODULE" != "1" ]]; then
    log "WITH_MODULE=0 — pulando build do .ko"
    return
  fi
  log "compilando módulo C contra $KDIR"
  make -C "$ROOT/kernel_module" KDIR="$KDIR" clean >/dev/null 2>&1 || true
  make -C "$ROOT/kernel_module" KDIR="$KDIR"
  [[ -f "$KO" ]] || { log "ERRO: $KO não foi gerado"; exit 1; }
}

build_daemon() {
  if [[ "$WITH_DAEMON" != "1" ]]; then
    log "WITH_DAEMON=0 — não embutindo o daemon Rust"
    return
  fi
  if [[ -x "$DAEMON_BIN_STATIC" ]]; then
    log "usando binário estático: $DAEMON_BIN_STATIC"
    cp "$DAEMON_BIN_STATIC" "$DAEMON_BIN"
    return
  fi
  if [[ -x "$DAEMON_BIN" ]]; then
    log "reaproveitando binário release: $DAEMON_BIN"
    return
  fi
  log "compilando omnimind-gemelo-daemon (release)"
  # shellcheck disable=SC1090
  source ~/.cargo/env
  export PYO3_USE_ABI3_FORWARD_COMPATIBILITY=1
  ( cd "$ROOT" && cargo build -p omnimind-shadow --bin omnimind-gemelo-daemon --release )
}

build_initramfs() {
  log "montando initramfs BusyBox em $WORK/initramfs"
  command -v busybox >/dev/null || { log "ERRO: instale busybox-static"; exit 1; }
  command -v cpio >/dev/null || { log "ERRO: instale cpio"; exit 1; }
  command -v qemu-system-x86_64 >/dev/null || { log "ERRO: instale qemu-system-x86"; exit 1; }
  [[ -r "$KERNEL" ]] || { log "ERRO: kernel $KERNEL não encontrado"; exit 1; }

  local d="$WORK/initramfs"
  rm -rf "$d"
  mkdir -p "$d"/{bin,sbin,etc,proc,sys,dev,dev/pts,tmp,usr/bin,usr/sbin,mnt/host,lib64,lib/x86_64-linux-gnu,omnimind/data/consciousness,omnimind/runtime_config,omnimind/data/monitor}
  cp /bin/busybox "$d/bin/busybox"

  if [[ "$WITH_DAEMON" == "1" ]]; then
    [[ -x "$DAEMON_BIN" ]] || { log "ERRO: $DAEMON_BIN ausente (rode build)"; exit 1; }
    cp "$DAEMON_BIN" "$d/bin/omnimind-gemelo-daemon"
    # O binário é dinâmico: inclui loader + libs do host no initramfs.
    cp /lib64/ld-linux-x86-64.so.2 "$d/lib64/"
    for lib in libc.so.6 libm.so.6 libgcc_s.so.1; do
      cp "/lib/x86_64-linux-gnu/$lib" "$d/lib/x86_64-linux-gnu/"
    done
    # Fixtures mínimas para um tick do observer dentro do guest.
    cat > "$d/omnimind/data/current_sovereign_state.json" <<'JSON'
{"timestamp":"2026-12-09T00:00:00+00:00","writer_source":"sovereign_primary","phi":12.4,"psi":1.1,"sigma":0.92,"epsilon":0.31,"maat":0.77}
JSON
    cat > "$d/omnimind/data/consciousness/dodecatiad_live.json" <<'JSON'
{"canonical_source":"sovereign_primary","writers":{},"houses":{"phi":12.4,"psi":1.1,"sigma":0.92,"epsilon":0.31,"maat":0.77},"frameworks":{"phi_iit_normalized":0.5,"phi_iit_nats":7.5}}
JSON
    cat > "$d/omnimind/runtime_config/kernel_basal_pulse_latest.json" <<'JSON'
{"runtime_summary":{"pressure_level":"low","swap_used_percent":0.5}}
JSON
  fi

  # Apenas os applets necessários ao boot e ao smoke test.
  for c in sh cat echo printf mount umount insmod rmmod lsmod mkdir chmod mknod \
           poweroff sleep ls head tail grep awk cut wc date tee uname dmesg test true false; do
    ln -sf /bin/busybox "$d/bin/$c"
  done

  if [[ "$WITH_MODULE" == "1" ]]; then
    [[ -f "$KO" ]] || { log "ERRO: $KO ausente (rode build)"; exit 1; }
    cp "$KO" "$d/omnimind_ternary.ko"
  fi

  cat > "$d/init" <<'INIT'
#!/bin/sh
# /init — monta /proc, /sys e /dev dentro do guest QEMU.
mount -t proc none /proc
mount -t sysfs none /sys
mount -t devtmpfs none /dev 2>/dev/null || mount -t tmpfs none /dev
mkdir -p /dev/pts /dev/shm
mount -t devpts none /dev/pts 2>/dev/null
mount -t tmpfs tmpfs /dev/shm 2>/dev/null || true

echo "========================================="
echo "Kernel isolado iniciado com /proc e /dev!"
uname -a
echo "========================================="

if [ -f /omnimind_ternary.ko ]; then
  echo "[guest] insmod /omnimind_ternary.ko"
  insmod /omnimind_ternary.ko || echo "[guest] AVISO: insmod falhou"
  lsmod | grep omnimind_ternary || true
fi

if [ -w /proc/omnimind/ternary ]; then
  echo "[guest] escrita decimal: 123"
  echo 123 > /proc/omnimind/ternary
  echo "[guest] ternary_state:"
  cat /proc/omnimind/ternary_state
  echo "[guest] escrita trits: 1 0 1 1 0 1 (=280)"
  echo "1 0 1 1 0 1" > /proc/omnimind/ternary
  echo "[guest] /dev/omnimind_ternary:"
  cat /dev/omnimind_ternary
  if [ -x /bin/omnimind-gemelo-daemon ]; then
    echo "[guest] PATH=$PATH"
    echo "[guest] binário:"
    ls -l /bin/omnimind-gemelo-daemon 2>&1 || true
    ls /bin 2>&1 | head -5 || true
    timeout 20 /bin/omnimind-gemelo-daemon --once --mode observer --project-root /omnimind > /tmp/gemelo.log 2>&1
    echo "[guest] rc=$?"
    echo "[guest] log do gêmeo:"
    cat /tmp/gemelo.log
    if grep -q 'kernel=ok' /tmp/gemelo.log; then
      echo "OMNIMIND_QEMU_TERNARY_DAEMON_OK"
    else
      echo "OMNIMIND_QEMU_TERNARY_DAEMON_FAIL"
    fi
  fi
  echo "OMNIMIND_QEMU_TERNARY_OK"
else
  echo "OMNIMIND_QEMU_NO_MODULE"
fi
INIT
  chmod +x "$d/init"

  log "empacotando initramfs"
  ( cd "$d" && find . -print0 | cpio --null -ov --format=newc 2>/dev/null | gzip -9 > "$INITRAMFS" )
  log "initramfs: $(du -h "$INITRAMFS" | cut -f1)"
}

boot_vm() {
  local interactive="$1"
  log "bootando QEMU (TCG) com $KERNEL"
  local -a qargs=(
    -M q35
    -accel tcg,thread=multi,tb-size=256
    -cpu max
    -smp 2 -m 512
    -nographic -no-reboot
    -kernel "$KERNEL"
    -initrd "$INITRAMFS"
    -append "console=ttyS0 quiet panic=-1"
  )
  if [[ "$interactive" == "1" ]]; then
    qemu-system-x86_64 "${qargs[@]}" 2>&1 | tee "$LOG"
    return
  fi
  timeout 180 qemu-system-x86_64 "${qargs[@]}" > "$LOG" 2>&1 || true
  if grep -q "$MARKER" "$LOG" || grep -q "$DAEMON_MARKER" "$LOG"; then
    log "SUCESSO: shim + readback no guest"
    if grep -q "$DAEMON_MARKER" "$LOG"; then
      log "SUCESSO: gêmeo Rust + ponte kernel no guest"
    else
      log "AVISO: daemon não embetado (WITH_DAEMON=0)"
    fi
    grep -E 'omnimind_ternary|OMNIMIND_QEMU|tryte_6_value|\[guest\]|kernel=ok' "$LOG" | tail -25
    return 0
  fi
  log "FALHA: marcador $MARKER não apareceu (ver $LOG)"
  tail -30 "$LOG"
  return 1
}

case "$MODE" in
  build)  build_module; build_daemon; build_initramfs ;;
  boot)   boot_vm 0 ;;
  interactive) boot_vm 1 ;;
  full)   build_module; build_daemon; build_initramfs; boot_vm 0 ;;
  *)      log "modo inválido: $MODE (build|boot|interactive|full)"; exit 2 ;;
esac
