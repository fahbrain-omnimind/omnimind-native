# Análise do servidor Erika/GGUF (`omni_worker`) — capacidade e métodos

> **Documento de referência externa.** Descreve o serviço de outro repositório,
> para contextualização. Não é dependência de execução do `omnimind-native`,
> que não importa esse código.

> **Escopo:** apenas estudo/ análise. **Não** foi copiado código Python para
> `omnimind-native` e **não** foi criado crate Rust no `omni_worker`. O servidor
> implementado em `omnimind-native/server/` é uma camada de controle/orquestração,
> não um servidor de inferência GGUF.

Fonte principal: `omni_worker` (clone em `/content/omni_worker`), especialmente
`src/omni_coworker/server/erika_gguf_server.py`,
`src/omni_coworker/server/quantized_loader.py`,
`src/omni_coworker/kernel_daemon/metastability.py`,
`src/omni_coworker/orchestration/swap_scheduler.py`,
`src/omni_coworker/soma/gpu_wear.py`, `scripts/omni_supervisor.sh` e
`scripts/start_omni_worker.sh`.

## 1. Topologia real descrita no repo (L4, 22.5 GiB)

| Serviço | Modelo/quantização | Porta | Recursos declarados | Observações |
|---|---|---|---|---|
| Brain analyst | Gemma 4 26B-A4B QAT Q4_0 + mmproj | :8098 | ~16.7 GiB, ~52 tok/s | `-ngl 99 -c 81920 -np 1` na tabela; `start_omni_worker.sh` usa 24 camadas/49K (offload parcial) |
| Brain executor | Gemma 4 E4B QAT Q4_0 (+ mmproj) | :8099 | ~3.4 GiB, ~18 tok/s | offload 28/42 na tabela; 99 camadas/12K no script |
| Judge (tier xl) | modelo pesado | :8100 | opcional | só quando há VRAM/capacidade |
| API worker | FastAPI (`omni-coworker serve`) | :8081 | ~882 MiB VRAM | soul/brain proxy/ops |
| State guard | loop 6h, snapshots tar.gz, retenção N=3 | — | — | `$OMNI_STATE_DIR/state_snapshots` |
| Swap scheduler | tick 600s + cooldown 300s | — | — | evict/reload do executor via `/erika/unload\|reload` |
| Soma/GPU wear | probe 60s no `kernel_daemon` | — | — | Arrhenius + Rainflow ASTM E1049-85 |
| Supervisor | `scripts/omni_supervisor.sh` | — | — | 60s, rate-limit 300s, circuit breaker 5 falhas |

Total declarado na L4: **~21.179 GiB pinned** (16.778 + 3.398 + 882), ~1.385 GiB livres,
sem vazamento em 500 casos / 6.996,8 s. Os brains sobem **seqüencialmente**
(warmup NF4 concorrente OOMa a L4).

## 2. Métodos do servidor Erika que são reutilizáveis

1. **Perfil de máquina com envelope real** (`metastability.py`):
   - envelopes TDP/tjmax por GPU (L4 72 W/90 °C, A100 400/93, H100 700/92, etc.);
   - tier por VRAM (≤6, ≤16, ≤48, >48);
   - CPU: load por core, headroom, núcleos expandíveis;
   - pressão só é legível contra a capacidade (40 W/84% VRAM é normal na L4,
     trivial na A100).
2. **Swap com histerese e segurança** (`swap_scheduler.py`):
   - evict executor quando VRAM ≥ 0,90 e executor ocioso; reload quando ≤ 0,75
     ou após 30 min desocupado, mas reload só com VRAM abaixo do limiar de evict;
   - nunca evict executor ocupado; evita carregar ~9 GB em GPU saturada.
3. **Desgaste físico** (`gpu_wear.py`):
   - Arrhenius (calibração `Ea = 0.0201 eV`), Rainflow ASTM E1049-85,
     gate com histerese; distingue VRAM alta de temperatura alta (falsos
     positivos/negativos do gate estático).
4. **Captura de ativação** (`erika_gguf_server.py`):
   - `llama-server` + `llama-eval-callback` (`cb_eval`) grava matrizes hidden;
   - NPZ com chave `vectors` (e `model`, `ts`, `task`) em
     `data/monitor/activation_vectors/*.npz`;
   - steering binário: header `<iif n_layers, hidden_dim, alpha>` + matriz
     float32 row-major; projeção determinística 15→hidden por QR;
   - endpoints `/erika/activations`, `/erika/affect`, `/erika/motor`,
     `/erika/steer/load`, `/erika/music/*`, `/erika/unload`, `/erika/reload`.
5. **Supervisor com circuit breaker** (`omni_supervisor.sh`):
   - sonda portas/pidfiles, publica evento no bus, re-roda `start_omni_worker.sh up`
     idempotente, rate-limit, max falhas, dedup de incidentes, snapshot JSON.
6. **Produção/estado**: `kernel_daemon` coleta soma/GPU/loop, `/soul/state`,
   SQLite `somatic_probes.sqlite`, `shared_workspace.sqlite`, etc.

## 3. O que NÃO transferir cegamente

- **Números de memória/tok/s** da L4 para outros tiers (A100/H100/L40S) ou para
  Qwen3-8B: são específicos de modelo, quantização, contexto e offload.
- **15 faces / projeção 15→hidden** do Gemma: é uma escolha de vocabulário/
  projeção do Erika-Gemma. Para Qwen3-8B, a dimensão e a projeção devem vir
  do metadata do GGUF/modelo (ou ser substituída por um alinhamento próprio).
- **Gemma 4 26B-A4B / E4B**: arquitetura MoE/dense e quantizações distintas;
  não hardcodar `-ngl`, ctx ou VRAM para o Qwen3-8B.
- **`/tmp/omni_llama_mps.bin` / `steer.bin`**: são convenções do llama.cpp
  `cb_eval`/steer; o consumidor C++/llama.cpp precisa do mesmo formato.

## 4. Implicações para Qwen3-8B na L4 (12 núcleos)

- 8B denso em Q4_K_M (~4–5 GB) cabe com folga na L4; permite contexto maior
  e/ou segundas réplicas/offload, mas o gargalo passa a ser **largura de banda
  da GPU e latência de CPU/IO**, não VRAM.
- Usar metadata do GGUF (`n_params`, `embedding_length`, `block_count`) para
  dimensionar `-ngl`, ctx e batch; não assumir camadas de Gemma.
- Qwen3 tem modo de raciocínio/thinking: o servidor deve expor/respeitar o
  parâmetro de chat template e não assumir resposta direta sempre.
- 12 núcleos: offload parcial, tokenização e carregamento de dados usam CPU;
  o perfil de máquina deve incluir `load_per_core`/`expandable_cores` para
  decidir se cabe escalonar sem degradar.
- Tiers cloud (prata/ouro etc.): mapear por VRAM/TDP/envelope, não pelo nome
  comercial; o mesmo `40 W/84%` pode ser normal em L4 e crítico em GPU pequena.

## 5. Como isso aparece no servidor novo (`omnimind-native/server/`)

- `machine_ternary.py`: envelope TDP/tjmax, tier por VRAM, trits por eixo
  (CPU/VRAM/thermal/power/RAM), agregação Kleene, persistência.
- `erika_server.py`: control plane com `/health`, `/v1/models` (model-agnostic),
  `/kernel/ternary`, `/daemon/tick`, `/production/state`, `/erika/activations`,
  `/erika/affect`, `/erika/motor`, `/erika/steer/status` e proxy opcional
  `/v1/chat/completions` para `ERIKA_UPSTREAM_URL`.
- O daemon Rust (`omnimind-gemelo-daemon`) continua sendo o quem escreve/valida
  o tryte no kernel e persiste `kernel_ternary_sync`; o servidor orquestra e
  expõe.
