#!/usr/bin/env bash
# SPDX-License-Identifier: CC-BY-NC-ND-4.0
# Valida o exporter nativo MPS->NPZ contra a implementacao Python de referencia.
# Uso: scripts/validate_mps_export.sh /path/mps.bin [out.npz]
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
if ! command -v cargo >/dev/null 2>&1; then
  for c in "$HOME/.cargo/env" "/usr/local/cargo/env"; do
    if [[ -f "$c" ]]; then . "$c"; break; fi
  done
fi
MPS="${1:?usage: $0 /path/mps.bin [out.npz]}"
OUT="${2:-/tmp/omnimind/mps_export_validation.npz}"
WORKER="${OMNI_WORKER_ROOT:-/content/omni_worker}"

cd "$ROOT"
cargo build -p omnimind-shadow --bin omnimind-mps-export

BIN="$ROOT/target/debug/omnimind-mps-export"
"$BIN" --mps "$MPS" --out "$OUT" \
  --model erika-27b --ts "$(date -u +%Y-%m-%dT%H:%M:%SZ)" --task validation

METRICS="${OUT}.metrics.json"
python3 - "$MPS" "$OUT" "$METRICS" "$WORKER" <<'PY'
import json
import os
import sys

import numpy as np

mps_path, out_npz, metrics_path, worker = sys.argv[1:5]
sys.path.insert(0, os.path.join(worker, "src"))
from omni_coworker.server import erika_gguf_server as s  # noqa: E402

raw = np.fromfile(mps_path, dtype=np.float32)
n, d = map(int, open(mps_path + ".meta").read().split()[:2])
vecs = raw.reshape(n, d).astype(np.float16)
_, _, py = s._compute_mps_from_vecs(vecs)
native = json.load(open(metrics_path))["mps_layer"]

print("python:", json.dumps(py, sort_keys=True))
print("rust:  ", json.dumps(native, sort_keys=True))
maxdiff = 0.0
for k, v in py.items():
    r = native.get(k)
    if isinstance(v, (int, float)) and isinstance(r, (int, float)):
        maxdiff = max(maxdiff, abs(float(v) - float(r)))
    elif v != r:
        raise SystemExit(f"mismatch in {k}: {v!r} != {r!r}")
print("max_numeric_diff:", maxdiff)
if maxdiff > 0.01:
    raise SystemExit("parity exceeded 0.01")

z = np.load(out_npz, allow_pickle=False)
assert list(z.keys()) == ["vectors", "model", "ts", "task"], z.keys()
assert z["vectors"].shape == (n, d), z["vectors"].shape
assert z["vectors"].dtype == np.float16, z["vectors"].dtype
assert np.array_equal(z["vectors"], raw.reshape(n, d).astype(np.float16))
print("NPZ_OK", z["vectors"].shape, z["vectors"].dtype, list(z.keys()))
PY