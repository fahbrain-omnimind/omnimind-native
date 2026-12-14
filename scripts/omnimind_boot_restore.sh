#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
#
# Boot restore for the OmniMind runtime: read the newest *valid* backup run
# from the private GDrive backup root and restore it into the run root
# (default $HOME/.local/share/omnimind/run) without ever overwriting live data.
#
# The heavy lifting (manifest hash, per-file SHA-256, restore_path safety,
# SQLite integrity_check, Parquet metadata) is done by
# scripts/omnimind_backup_restore.py; this script only orchestrates the boot
# sequencing, the live-data guard, private permissions and the boot journal.
#
# It never walks /content/drive recursively: only the immediate children of
# the backup root are listed (one run = one directory).
#
# Exit codes: 0 restored / skipped (live data kept) / dry-run OK
#             1 restore or verification failure
#             2 unsafe state (services running, backup root missing, bad args)
#             3 no valid backup run found
#
# Usage:
#   omnimind_boot_restore.sh                  # restore at boot (skips if live data)
#   omnimind_boot_restore.sh --dry-run        # verify newest run, write nothing
#   omnimind_boot_restore.sh --replace        # move live run root aside, restore
#   omnimind_boot_restore.sh --run-id ID      # restore one specific run
#   omnimind_boot_restore.sh --print-systemd-unit
set -euo pipefail
umask 077

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
RESTORE_PY="${SCRIPT_DIR}/omnimind_backup_restore.py"

RUN_ROOT="${OMNIMIND_RUN_ROOT:-$HOME/.local/share/omnimind/run}"
GDRIVE_ROOT="${OMNIMIND_GDRIVE_BACKUP_ROOT:-/content/drive/MyDrive/omnimind_native_backups/runtime}"
LOCAL_ROOT="${OMNIMIND_LOCAL_BACKUP_ROOT:-/tmp/omnimind/omnimind_backups_runtime}"
PYTHON="${OMNIMIND_PYTHON:-}"
if [[ -z "$PYTHON" ]]; then
  # Prefer an interpreter that can read Parquet metadata (integrity check);
  # fall back to the PATH python3 when pyarrow is unavailable everywhere.
  PYTHON="python3"
  if ! "$PYTHON" -c 'import pyarrow.parquet' >/dev/null 2>&1; then
    if [[ -x /usr/bin/python3 ]] && /usr/bin/python3 -c 'import pyarrow.parquet' >/dev/null 2>&1; then
      PYTHON=/usr/bin/python3
    fi
  fi
fi
JOURNAL="${OMNIMIND_BOOT_RESTORE_JOURNAL:-/tmp/omnimind/boot_restore.json}"

DRY_RUN=0
REPLACE=0
FORCE=0
RUN_ID=""
PRINT_UNIT=0

usage() {
  sed -n '2,30p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
}

die() { printf 'ERROR: %s\n' "$*" >&2; exit "${EXIT_CODE:-2}"; }

while [[ $# -gt 0 ]]; do
  case "$1" in
    --dry-run) DRY_RUN=1 ;;
    --replace) REPLACE=1 ;;
    --force) FORCE=1 ;;
    --run-id) shift; [[ $# -gt 0 ]] || die "--run-id needs a value"; RUN_ID="$1" ;;
    --run-root) shift; [[ $# -gt 0 ]] || die "--run-root needs a value"; RUN_ROOT="$1" ;;
    --gdrive-root) shift; [[ $# -gt 0 ]] || die "--gdrive-root needs a value"; GDRIVE_ROOT="$1" ;;
    --local-root) shift; [[ $# -gt 0 ]] || die "--local-root needs a value"; LOCAL_ROOT="$1" ;;
    --journal) shift; [[ $# -gt 0 ]] || die "--journal needs a value"; JOURNAL="$1" ;;
    --print-systemd-unit) PRINT_UNIT=1 ;;
    -h|--help) usage; exit 0 ;;
    *) die "unknown argument: $1" ;;
  esac
  shift
done

if [[ "$PRINT_UNIT" = "1" ]]; then
  cat <<UNIT
# /etc/systemd/system/omnimind-boot-restore.service  (real machine, not the VM)
# Install only where systemd is PID1 and the run root is persistent.
[Unit]
Description=OmniMind runtime restore from the private GDrive backup
DefaultDependencies=no
After=local-fs.target network-online.target
Wants=network-online.target
Before=omnimind-integration-loop.service omnimind-workspace.service omnimind-kernel-core.service omnimind-mesh.service

[Service]
Type=oneshot
Environment=OMNIMIND_RUN_ROOT=${RUN_ROOT}
Environment=OMNIMIND_GDRIVE_BACKUP_ROOT=${GDRIVE_ROOT}
Environment=OMNIMIND_LOCAL_BACKUP_ROOT=${LOCAL_ROOT}
ExecStart=${SCRIPT_DIR}/omnimind_boot_restore.sh
RemainAfterExit=yes

[Install]
WantedBy=multi-user.target
UNIT
  exit 0
fi

# --- preconditions -----------------------------------------------------------
[[ -f "$RESTORE_PY" ]] || { EXIT_CODE=2 die "restore helper not found: $RESTORE_PY"; }
command -v "$PYTHON" >/dev/null 2>&1 || { EXIT_CODE=2 die "python not found: $PYTHON"; }
"$PYTHON" -c 'import sqlite3, json, hashlib' >/dev/null 2>&1 \
  || { EXIT_CODE=2 die "python lacks sqlite3/json: $PYTHON"; }
[[ -d "$GDRIVE_ROOT" ]] || { EXIT_CODE=2 die "private backup root unavailable: $GDRIVE_ROOT"; }

mkdir -p "$(dirname -- "$JOURNAL")"
chmod 0700 "$(dirname -- "$JOURNAL")" 2>/dev/null || true

# --- pick the run ------------------------------------------------------------
if [[ -z "$RUN_ID" ]]; then
  LIST_JSON="$("$PYTHON" "$RESTORE_PY" --list \
    --gdrive-root "$GDRIVE_ROOT" --local-root "$LOCAL_ROOT")" || {
    EXIT_CODE=3 die "cannot list backups under $GDRIVE_ROOT";
  }
  RUN_ID="$("$PYTHON" -c '
import json, sys
data = json.load(sys.stdin)
runs = [r for r in data.get("runs", []) if r.get("status") == "valid"]
runs.sort(key=lambda r: r["run_id"], reverse=True)
runs.sort(key=lambda r: 0 if r.get("location") == "gdrive" else 1)
print(runs[0]["run_id"] if runs else "")
' <<<"$LIST_JSON")" || { EXIT_CODE=3 die "cannot parse backup list"; }
  if [[ -z "$RUN_ID" ]]; then
    EXIT_CODE=3 die "no valid backup run in $GDRIVE_ROOT or $LOCAL_ROOT"
  fi
fi

# --- live-data guard ---------------------------------------------------------
live_dirs=()
if [[ -d "$RUN_ROOT" ]]; then
  while IFS= read -r state_db; do
    live_dirs+=("$(dirname -- "$state_db")")
  done < <(find "$RUN_ROOT" -mindepth 2 -maxdepth 2 -type f -name 'state.sqlite' 2>/dev/null || true)
fi

running_services=""
if command -v pgrep >/dev/null 2>&1; then
  running_services="$(pgrep -af "omnimind-[a-z0-9-]+-service.*--state-dir $RUN_ROOT" 2>/dev/null || true)"
fi

report_skipped() {
  "$PYTHON" - "$JOURNAL" "$RUN_ID" "$RUN_ROOT" "$GDRIVE_ROOT" "${#live_dirs[@]}" <<'PY'
import json, os, sys, time
journal, run_id, run_root, gdrive, live_count = sys.argv[1:6]
payload = {
    "schema": "omnimind-boot-restore-v1",
    "status": "skipped_live_data",
    "reason": "run root already holds live state; refusing to overwrite",
    "run_id": run_id,
    "run_root": run_root,
    "gdrive_root": gdrive,
    "live_state_dirs": int(live_count),
    "finished_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
}
tmp = journal + ".tmp"
with open(tmp, "w", encoding="utf-8") as fh:
    json.dump(payload, fh, ensure_ascii=False, indent=2)
    fh.write("\n")
os.chmod(tmp, 0o600)
os.replace(tmp, journal)
print(json.dumps(payload, ensure_ascii=False))
PY
}

if [[ "$DRY_RUN" = "0" && ${#live_dirs[@]} -gt 0 && "$REPLACE" = "0" ]]; then
  # A boot on a fresh /tmp has no live data. Data present means someone is
  # already running here: keep it and report, never overwrite silently.
  report_skipped
  exit 0
fi

if [[ -n "$running_services" && "$FORCE" = "0" && "$DRY_RUN" = "0" ]]; then
  printf '%s\n' "$running_services" >&2
  EXIT_CODE=2 die "services are running against $RUN_ROOT; stop them or pass --force"
fi

# --- verify (and stop here on --dry-run) -------------------------------------
DRY_JSON="$("$PYTHON" "$RESTORE_PY" --run-id "$RUN_ID" \
  --gdrive-root "$GDRIVE_ROOT" --local-root "$LOCAL_ROOT" --dry-run)" || {
  EXIT_CODE=1 die "backup verification failed for run $RUN_ID";
}

if [[ "$DRY_RUN" = "1" ]]; then
  "$PYTHON" - "$DRY_JSON" "$RUN_ROOT" "$REPLACE" "${#live_dirs[@]}" "$running_services" <<'PY'
import json, sys
dry = json.loads(sys.argv[1])
payload = {
    "ok": True,
    "dry_run": True,
    "run_id": dry.get("run_id"),
    "files": dry.get("files"),
    "bytes": dry.get("bytes"),
    "restore_files": dry.get("restore_files"),
    "restore_roots": dry.get("restore_roots", []),
    "target": sys.argv[2],
    "live_state_dirs": int(sys.argv[4]),
    "services_running": bool(sys.argv[5].strip()),
    "would_replace_live_data": bool(int(sys.argv[4])) and bool(int(sys.argv[3])),
    "would_skip_live_data": bool(int(sys.argv[4])) and not bool(int(sys.argv[3])),
}
print(json.dumps(payload, ensure_ascii=False, indent=2))
PY
  exit 0
fi

# --- restore into a fresh sibling, then swap ---------------------------------
STAMP="$(date -u +%Y%m%dT%H%M%SZ)"
STAGING="${RUN_ROOT}.boot-restore-${STAMP}"
MOVED_ASIDE=""

cleanup_on_error() {
  status=$?
  if [[ "$status" -ne 0 ]]; then
    rm -rf -- "$STAGING" 2>/dev/null || true
    if [[ -n "$MOVED_ASIDE" && -d "$MOVED_ASIDE" && ! -d "$RUN_ROOT" ]]; then
      mv -- "$MOVED_ASIDE" "$RUN_ROOT" 2>/dev/null || true
    fi
  fi
}
trap cleanup_on_error EXIT

if [[ -d "$RUN_ROOT" ]]; then
  if [[ ${#live_dirs[@]} -gt 0 ]]; then
    MOVED_ASIDE="${RUN_ROOT}.pre-restore-${STAMP}"
    mv -- "$RUN_ROOT" "$MOVED_ASIDE"
  elif [[ -z "$(ls -A "$RUN_ROOT" 2>/dev/null || true)" ]]; then
    rmdir -- "$RUN_ROOT"
  else
    EXIT_CODE=2 die "run root $RUN_ROOT is non-empty but has no state.sqlite; inspect it"
  fi
fi

"$PYTHON" "$RESTORE_PY" --run-id "$RUN_ID" \
  --gdrive-root "$GDRIVE_ROOT" --local-root "$LOCAL_ROOT" \
  --target "$STAGING" >/dev/null || { EXIT_CODE=1 die "restore failed for run $RUN_ID"; }

# Restore wrote the tree with 0700 dirs / 0600 files; enforce it again in case
# the target filesystem (FUSE) dropped modes.
find "$STAGING" -type d -exec chmod 0700 {} + 2>/dev/null || true
find "$STAGING" -type f -exec chmod 0600 {} + 2>/dev/null || true
chmod 0700 "$STAGING"

mv -- "$STAGING" "$RUN_ROOT"
chmod 0700 "$RUN_ROOT"

# --- post-restore gate + journal --------------------------------------------
"$PYTHON" - "$RUN_ROOT" "$JOURNAL" "$RUN_ID" "$GDRIVE_ROOT" "$MOVED_ASIDE" <<'PY'
import json, os, sys, time
run_root, journal, run_id, gdrive, moved = sys.argv[1:6]
report_path = os.path.join(run_root, "_RESTORE_REPORT.json")
with open(report_path, encoding="utf-8") as fh:
    report = json.load(fh)
integrity = report.get("integrity") or {}
errors = integrity.get("errors") or []
if report.get("ok") is not True or errors:
    raise SystemExit("restore report not ok: " + "; ".join(errors[:5]))
manifest_sha = None
try:
    marker_path = os.path.join(gdrive, run_id, "_RESTORATION_POINT.json")
    with open(marker_path, encoding="utf-8") as fh:
        manifest_sha = json.load(fh).get("manifest_sha256")
except (OSError, ValueError):
    manifest_sha = None
payload = {
    "schema": "omnimind-boot-restore-v1",
    "status": "restored",
    "ok": True,
    "run_id": run_id,
    "run_root": run_root,
    "gdrive_root": gdrive,
    "source_manifest_sha256": manifest_sha,
    "files": report.get("files"),
    "bytes": report.get("bytes"),
    "restore_files": report.get("restore_files"),
    "restore_roots": report.get("restore_roots", []),
    "sha256_verified": report.get("files"),
    "sqlite_checked": integrity.get("sqlite_checked"),
    "sqlite_ok": integrity.get("sqlite_ok"),
    "sqlite_rows": integrity.get("sqlite_rows"),
    "parquet_checked": integrity.get("parquet_checked"),
    "parquet_ok": integrity.get("parquet_ok"),
    "parquet_rows": integrity.get("parquet_rows"),
    "parquet_skipped_no_pyarrow": integrity.get("parquet_skipped_no_pyarrow"),
    "replaced_previous_run_root": moved or None,
    "finished_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
}
tmp = journal + ".tmp"
with open(tmp, "w", encoding="utf-8") as fh:
    json.dump(payload, fh, ensure_ascii=False, indent=2)
    fh.write("\n")
os.chmod(tmp, 0o600)
os.replace(tmp, journal)
print(json.dumps(payload, ensure_ascii=False, indent=2))
PY

trap - EXIT
exit 0
