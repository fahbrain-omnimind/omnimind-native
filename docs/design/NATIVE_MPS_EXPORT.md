# Exportador nativo MPS → NPZ + métricas (`omnimind-mps-export`)

## O que é

Binário Rust em `crates/omnimind-shadow/src/bin/omnimind-mps-export.rs`.
Lê o MPS escrito pelo `llama-server` patchado (`cb_eval`: `mps.bin` float32
layer-major + `mps.bin.meta` com `n_layers hidden`) e grava:

- NPZ compatível com `np.load`: `vectors` (float16, `(n_layers, hidden)`),
  `model`, `ts`, `task` (arrays 0-d Unicode);
- sidecar JSON com `layers` (norm/mean/std por camada), `motor` e `mps_layer`
  (chi_eff, entropia SVD, bond dimension, IPR, PR, contract drift).

Implementação: `nalgebra` (SVD), `half` (float16), `zip` (NPZ/ZIP DEFLATE).
Não chama Python.

## Paridade validada (64×5120, 27B qwen35)

Com o MPS do smoke L4 (`/tmp/omnimind/extract2/mps.bin`), contra
`_compute_mps_from_vecs` do Python:

| Métrica | Python | Rust | diff |
|---|---:|---:|---:|
| chi_eff_mean | 13.7225 | 13.7225 | 0 |
| chi_eff_max | 37.4285 | 37.4272 | 0.0013 |
| svd_entropy_mean | 0.2411 | 0.2411 | 0 |
| bond_dim_max_mean | 64.0 | 64.0 | 0 |
| ipr_mean | 0.003468 | 0.003467 | 1e-6 |
| pr_traj | 2.5443 | 2.5444 | 0.0001 |
| contract_drift | 0.6531 | 0.653 | 0.0001 |

NPZ: chaves `vectors/model/ts/task`, `vectors` `(64,5120) float16`, strings
0-d corretas, e `vectors` igual ao MPS casted para float16 (`array_equal=True`).

Reproduzir:

```bash
cd /content/omnimind-native
cargo build -p omnimind-shadow --bin omnimind-mps-export
target/debug/omnimind-mps-export \
  --mps /tmp/omnimind/extract2/mps.bin \
  --out /tmp/omnimind/native.npz \
  --model erika-27b --ts 2026-12-10T00:00:00Z --task validation
python3 - <<'PY'
import numpy as np, json, sys
sys.path.insert(0, "/content/omni_worker/src")
from omni_coworker.server import erika_gguf_server as s
raw = np.fromfile("/tmp/omnimind/extract2/mps.bin", dtype=np.float32)
_, _, py = s._compute_mps_from_vecs(raw.reshape(64, 5120).astype(np.float16))
native = json.load(open("/tmp/omnimind/native.npz.metrics.json"))["mps_layer"]
print(py)
print(native)
z = np.load("/tmp/omnimind/native.npz")
print(z["vectors"].shape, z["vectors"].dtype, list(z.keys()))
PY
```

`scripts/validate_mps_export.sh` automatiza build + execução + comparação
(max diff e checagem do NPZ).

## Limites/status

- **Componente validado** (compila, roda, paridade de métricas e NPZ neste
  tamanho). Não é benchmark semântico nem validação da extração completa.
- A **orquestração HTTP/convite** (servidor Erika em Python, proxy, swap) continua
  transitoria; este exporter é o primeiro componente nativo de extração. A port
  completa do servidor para Rust/C++ e a integração ao motor LLM ficam
  **pendentes** (ver `docs/design/PYTHON_NATIVE_PORT.md`).
- O MPS pode ter 64 camadas principais + bloco MTP 64 fora do forward; o exporter
  usa o `.meta` efetivo (64). Para MTP/draft seria outra cabeça.
- Métricas são proxies espectrais/MPS, não Φ causal nem consciência.