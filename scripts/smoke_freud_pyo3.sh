#!/usr/bin/env bash
# Smoke de runtime da surface PyO3 freud10d + 3 pyfunctions do kernel_compute.
# Builda a extensão release, carrega o .so direto e valida o contrato Kilombo.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
export PATH="$HOME/.cargo/bin:$PATH"
LOG="${OMNI_SMOKE_LOG:-/tmp/omnimind/smoke_freud_build.log}"
mkdir -p "$(dirname "$LOG")"

echo "== build extensão release =="
if ! cargo build -p omnimind-py --release >"$LOG" 2>&1; then
  echo "build falhou; log: $LOG" >&2
  tail -80 "$LOG" >&2
  exit 1
fi

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
cp target/release/libomnimind_native.so "$TMP/omnimind_native.so"

python3 - "$TMP" <<'PY'
import sys
sys.path.insert(0, sys.argv[1])
import omnimind_native as o

assert o.N_DIMS == 10, o.N_DIMS
assert o.FORWARD_ITERS == 5, o.FORWARD_ITERS
assert hasattr(o, "Freud10DApparatus")
assert hasattr(o, "freudian_values_from_state")
for name in (
    "neutrosophic_three_region_encode",
    "neutrosophic_edge_admissible",
    "neutrosophic_filtration_nested_ok",
):
    assert hasattr(o, name), name

app = o.Freud10DApparatus(128)
assert app.version() == o.__version__
omega, state = app.forward([0.5, -0.25, 0.75])
assert abs(omega - 0.18454574048519135) < 1e-6, omega
assert len(state) == 10

sd = app.state_dict()
assert list(sd.keys()) == [
    "phi", "psi", "omega", "theta", "upsilon",
    "xi", "zeta", "eta", "kappa", "lambda_",
], list(sd.keys())

topo = app.topographic_flow()
assert abs(topo["repression"] - 0.30000001192092896) < 1e-6, topo
assert abs(topo["return_repressed"] - 0.20000000298023224) < 1e-6, topo

m = app.get_10d_metrics()
assert abs(m["tension"] - 1.1734628677368164) < 1e-6, m["tension"]
assert m["pleasure"] == 0.0, m["pleasure"]  # só um step: sem prazer ainda
assert set(m["state_10d"]) == set(state)

n = app.neutrosophic_state()["phi"]
assert abs(n["T"] - 0.0734134390950203) < 1e-6, n
assert abs(n["I"] - 0.9265865609049797) < 1e-6, n
assert n["F"] == 0.0, n  # convenção Kilombo: media_abs < 0.5

op, reason = app.inrc_recommend()
assert op == "N" and reason.startswith("stagnant_field_mean_abs="), (op, reason)

fr = o.freudian_values_from_state(state)
assert abs(fr["omega"] - omega) < 1e-12
assert abs(fr["sigma"] - state[7]) < 1e-12
assert abs(fr["epsilon"] - state[5]) < 1e-12

assert o.neutrosophic_three_region_encode(0.5, 0.0, 1.0) == (0.5, 1.0, 0.0)
assert o.neutrosophic_edge_admissible(0.5, 0.5, 0.5, 0.5, 0.5, 0.5) is True
assert o.neutrosophic_edge_admissible(0.49, 0.5, 0.5, 0.5, 0.5, 0.5) is False
assert o.neutrosophic_filtration_nested_ok(0.2, 0.8, 0.3, 0.3, 0.7, 0.2) is True
assert o.neutrosophic_filtration_nested_ok(0.3, 0.7, 0.2, 0.2, 0.7, 0.2) is False

app.reset()
assert app.tension_history_len == 0
assert app.state_vector == [0.0] * 10, app.state_vector

print("freud PyO3 smoke OK (surface + 3 pyfunctions + reset)")
PY