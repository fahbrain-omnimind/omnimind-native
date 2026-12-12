# Port Python → Rust/C++ no caminho LLM/extracao

> Inventário de portação, não dependencia de execucao. O nativo nao importa o
> codigo de `omni_worker`; este documento apenas lista o que ainda e Python no
> caminho e o que ja foi portado.

## Inventario

Ja nativo (crates/PyO3): `omnimind-kernel-core`, `workspace-core`,
`integration-loop`, `shadow` (daemon/gemelo), `bayesian`, `shm`, `vector`,
`affect`, `ternary`, `septenary`, `consciousness`, `iit`, `admissibility`,
`omnimind-py`.

Ainda Python no caminho LLM/extracao (pendente de port):
- `omni_worker/.../server/erika_gguf_server.py` — leitura MPS, captura NPZ,
  proxy HTTP, orquestracao do llama-server;
- `omni_worker/.../activation_beta/hidden_spectral.py` — SVD/effective rank/
  bond dims (usa `_compute_mps_from_vecs` no server);
- `omnimind-native/server/erika_server.py` — control plane/proxy FastAPI;
- `omnimind-native/scripts/supervisor_erika.py` — ops/health/restart/audit;
- `omni_worker/scripts/start_omni_worker.sh` — orchestrator bash (topologia
  dual-brain Gemma).

O motor de inferencia **nao deve ser reescrito em Rust puro**: manter
llama.cpp C++ com o patch `cb_eval` (ou llama.rs) e adicionar um host/reader
nativo. MTP/nextn e ctx 262k são suportes do motor, não do exporter.

## Princípio

Não reescrever inferência; tirar do Python o hot path de leitura/escrita/
metricas/orquestracao, com schema/ABI congelado, feature flag e rollback. O
per-token deve ser nativo; a captura/ring buffer pode ser fora do loop.

## Plano M1–M6

- **M1 — congelar schema/ABI**: MPS/meta, NPZ (`vectors` f16, `model/ts/task`),
  metrics JSON, ring buffer, códigos de erro; fixtures/golden. O exporter já
  escreve o NPZ e o sidecar; este passo formaliza o contrato.
- **M2 — spectral/writer nativo + golden tests**: exporter (feito) + testes
  de paridade contra numpy em fixtures fixas (até aqui max diff 0.0013 em
  64×5120) e property tests; ring buffer/limpeza; integração com host/daemon.
- **M3 — host/supervisor/health/state/audit em Rust** (daemon já é Rust;
  supervisor Python pendente): systemd/loop, tolerâncias de metricas, circuit
  breaker, sem matar saudáveis por audit.
- **M4 — steering com vetores reais do modelo** (não o projetor
  determinístico), ablations/avaliação causal; decisão explícita sobre 464D→
  5120.
- **M5 — integração ao motor**: llama.cpp C++ cb_eval patch ou llama.rs +
  host Rust; hook/callback para MTP/nextn/KV quando o motor suportar; sem
  reescrever decode.
- **M6 — paridade/rollout**: paridade f16/BLAS, latência/VRAM, benchmark 27B
  (pendente), feature flag/rollback, doc do que não é validado.

## Critérios de aceite

- Paridade numérica (golden/property) e falha/recovery; sem Python no hot path;
  benchmark/VRAM/latência; rollback; artefatos NPZ/metricas reproduzíveis.

## Riscos / não-claim

- Paridade f16/BLAS, API do llama.cpp, MTP/nextn/262k, VRAM.
- "229x" é kernel puro, não ponta a ponta; não há benchmark do 27B.
- Phi overflow/clamp e IIT 4.0 φ_s/Φ são problemas separados, não resolvidos
  por este port.
- Não dizer "port 100%/completo" nem "extrativacao validada" antes de M6.