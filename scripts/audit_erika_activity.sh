#!/usr/bin/env bash
# Read-only Erika activity/readiness audit wrapper.
#
# Uses scripts/audit_activity_readiness.py, which reuses server.erika_status
# and probes read-only HTTP endpoints. It does not call the persisting
# /machine/ternary default and does not write kernels/steer config.
#
# Exit codes: 0 OK (warnings allowed), 1 degraded/error/HTTP failure,
# 2 usage/infrastructure, 3 strict side-effect violation.
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
exec python3 "$ROOT/scripts/audit_activity_readiness.py" "$@"
