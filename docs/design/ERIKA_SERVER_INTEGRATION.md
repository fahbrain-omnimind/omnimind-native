# Servidor Erika de controle — integração com kernel, daemon e máquina ternária

Arquivo: `server/erika_server.py` (FastAPI) + `server/machine_ternary.py`.
Este servidor **orquestra**; a inferência GGUF fica no upstream
(`llama-server`/llama.cpp, ex.: Qwen3-8B) via `ERIKA_UPSTREAM_URL`.

## 1. Arquitetura

```
Cliente (OpenAI-compatible)
        │
        ▼
erika_server.py (FastAPI, :8081)
   ├─ /kernel/ternary        ↔ /proc/omnimind/ternary + ternary_state
   ├─ /daemon/tick           ──► omnimind-gemelo-daemon (Rust, --once)
   │                              └─ escreve tryte no kernel, valida readback,
   │                                 persiste gemelo_snapshots/shadow_telemetry/
   │                                 kernel_ternary_sync (SQLite WAL)
   ├─ /production/state      ◄── as mesmas tabelas + histórico da máquina
   ├─ /machine/ternary    ──► trits {-1,0,+1} + Kleene (CPU/VRAM/thermal/power/RAM)
   ├─ /machine/state      ◄── histórico da máquina SOMENTE LEITURA
   ├─ /erika/activations  ◄── data/monitor/activation_vectors/*.npz
   ├─ /erika/status       ◄── prontidão/read-only dos bancos/atividades
   └─ /v1/chat/completions ──► ERIKA_UPSTREAM_URL (/v1/chat/completions)
```

O daemon Rust é o dono da escrita/leitura do tryte no kernel (ponte opt-in) e da
persistência; o servidor adiciona descoberta, auditoria, proxy e o modelo de
máquina ternária. Nada aqui executa kill/restart ou altera o veredito do gêmeo.

## 2. Endpoints

| Método | Rota | Uso |
|---|---|---|
| GET | `/health` | máquina, binário do daemon, paths do kernel, DB, upstream |
| GET | `/v1/models` | modelo configurado (model-agnostic; sem hardcode Gemma) |
| POST | `/kernel/ternary/write` | `{"value":123}` ou `{"value":280,"as_trits":true}`; lê e compara |
| GET | `/kernel/ternary` | estado atual do shim (`tryte_6_value`, `seq`, `writes`, `trits`) |
| POST | `/daemon/tick` | `{"bridge":true,"mode":"observer"}`; roda 1 tick e devolve `kernel_sync` |
| GET | `/production/state` | contagens e últimas linhas das 3 tabelas + máquina/histórico |
| GET | `/machine/ternary` | estado ternário da máquina; **persiste por padrão**; `?persist=false` é read-only |
| GET | `/machine/state` | histórico da máquina **somente leitura** (não persiste) |
| GET | `/erika/status` | prontidão/read-only: bancos, contagens/idades, NULL/erros/skipped, ativações, steer e flags; não escreve |
| GET | `/erika/activations?vectors=1&limit=20` | lista NPZ e, opcional, preview dos `vectors` (carrega o array; uso consciente) |
| GET | `/erika/affect`, `/erika/motor` | resumos das capturas NPZ mais recentes |
| GET | `/erika/steer/status` | estado de steering se houver `runtime_config/steer_state.json` |
| POST | `/v1/chat/completions` | proxy para `ERIKA_UPSTREAM_URL` (se configurado) |

Exemplos:

```bash
# 1 tick com ponte kernel (usa /proc/omnimind/* se o módulo carregado)
curl -sX POST localhost:8081/daemon/tick -H 'content-type: application/json' \
  -d '{"bridge":true,"mode":"observer"}' | jq

# escrita/leitura direta no shim (decimal)
curl -sX POST localhost:8081/kernel/ternary/write \
  -H 'content-type: application/json' -d '{"value":280}' | jq

# mesma escrita em 6 trits
curl -sX POST localhost:8081/kernel/ternary/write \
  -H 'content-type: application/json' -d '{"value":280,"as_trits":true}' | jq

cat /proc/omnimind/ternary_state
```

## 3. Variáveis de ambiente

| Variável | Padrão | Efeito |
|---|---|---|
| `OMNI_PROJECT_ROOT` | `cwd` | raiz do projeto (fixtures, DB) |
| `OMNI_DAEMON_BIN` | `$ROOT/target/release/omnimind-gemelo-daemon` | binário do daemon |
| `OMNI_GEMELO_DB` | `$ROOT/data/monitor/sovereign_gemelo_runtime.sqlite` | DB WAL do gêmeo |
| `OMNI_MACHINE_TERNARY_DB` | `$ROOT/data/monitor/machine_ternary.sqlite` | DB do modelo ternário |
| `OMNI_KERNEL_TERNARY_WRITE/READ` | `/proc/omnimind/ternary`, `/proc/omnimind/ternary_state` | endpoints do shim |
| `OMNI_ACT_VEC_DIR` | `$ROOT/data/monitor/activation_vectors` | diretório de NPZ |
| `OMNI_GEMELO_SHM` | vazio | `--shm-path` do daemon (útil em testes/Colab) |
| `ERIKA_UPSTREAM_URL` | vazio | base do upstream para proxy chat |
| `ERIKA_MODEL_ID/QUANT/CTX_SIZE/N_GPU_LAYERS` | `qwen3-8b`, `Q4_K_M`, `8192`, `99` | metadados em `/v1/models` |
| `OMNI_DAEMON_TIMEOUT_S` | `60` | timeout do tick |

## 4. Modelo de máquina ternária

- Eixos: CPU (`load1/threads`), VRAM (`used/total`), térmico (temp vs tjmax),
  potência (W vs TDP), RAM (usado/total).
- Bandas configuráveis (`OMNI_CPU_WARN/CRIT`, etc.): crit → `-1`, warn → `0`,
  senão `+1`. Sem GPU, térmico/potência não entram como evidência.
- Agregação: Kleene min — qualquer `-1` → `-1`; senão qualquer `0` → `0`;
  senão `+1`.
- Envelope TDP/tjmax por modelo (L4 72/90, A100 400/93, etc.) e override por
  env; tier por VRAM; `cycle_budget_s` para orquestração por carga.
- Persistência em `machine_ternary_state` (WAL), consultável em
  `/machine/ternary` e `/production/state`.

Isso é a "máquina não binária": o gêmeo escreve 6 trits no kernel, e o servidor
classifica a máquina que o hospeda em trits por eixo, sem binarizar pressão.

## 5. Rodando

```bash
cd /content/omnimind-native
source ~/.cargo/env
export PYO3_USE_ABI3_FORWARD_COMPATIBILITY=1
cargo build -p omnimind-shadow --bin omnimind-gemelo-daemon

# opcional: módulo kernel no i5/guest QEMU (ver kernel_module/ e docs/QEMU_TCG_NO_KVM.md)
# sem módulo, use paths simulados:
# export OMNI_KERNEL_TERNARY_WRITE=/tmp/ternary OMNI_KERNEL_TERNARY_READ=/tmp/ternary_state

uvicorn server.erika_server:app --host 127.0.0.1 --port 8081
# ou: bash scripts/run_erika_server.sh
```

Testes (sem GPU/kernel; usam arquivos temporários e o binário debug do daemon):

```bash
python3 -m pytest -q tests/test_erika_server.py
# 26 passed
```

O teste end-to-end: um tick sem ponte descobre o `tryte` enviado, escreve o
readback correspondente e repete ticks até a ponte convergir (`ok=1`), validando
daemon + proc + auditoria SQLite.

### Authentication and binding (default: fail-closed loopback)

- Default bind is `127.0.0.1`. Loopback requests are auto-authenticated as
  local clients; no token is required in this default mode.
- Set `OMNI_ERIKA_API_TOKEN` (or `OMNI_ERIKA_API_TOKEN_FILE`, pointing to a
  `0600` file) to require a bearer token (`Authorization: Bearer ...`) or
  `X-API-Key` for every endpoint except `/health`, including loopback.
- `OMNI_ERIKA_REQUIRE_AUTH=1` forces token auth even on loopback and fails
  closed (503) if no usable token is configured. Use it when the control plane
  is behind a reverse proxy or when implicit loopback trust is unacceptable.
- A non-loopback client without a usable token fails closed (503) unless
  `OMNI_ERIKA_ALLOW_INSECURE_NO_AUTH=1` is set explicitly (insecure; not for
  production). The launcher/`__main__` default to `127.0.0.1`, and
  `scripts/run_erika_server.sh` refuses to start a non-loopback bind without a
  token. Remote clients are denied even if a wildcard bind is used directly.
- Tokens belong in environment/secret managers or a `0600` token file; never
  commit them. `scripts/audit_erika_runtime.sh` picks up
  `OMNI_ERIKA_API_TOKEN(_FILE)` automatically.

## 6. Upstream Qwen3-8B (inferência)

O servidor não carrega o GGUF. Para chat, suba o modelo em outro processo
(llama.cpp/llama-server) e aponte o proxy:

```bash
ERIKA_UPSTREAM_URL=http://127.0.0.1:8098 uvicorn server.erika_server:app --port 8081
```

Exemplo conceitual de llama-server (ajuste quantização/ctx/offload ao GGUF e à
máquina; não hardcode da L4):

```bash
llama-server -m qwen3-8b-Q4_K_M.gguf -ngl 99 -c 8192 --port 8098 --host 127.0.0.1
```

O `/v1/chat/completions` repassa o body e devolve o upstream. Sem upstream, a
rota responde 502 com instruções (falha explícita, não silenciosa).

## 7. Colab/QEMU e limites

- Sem `/dev/kvm`/headers, o `.ko` não carrega na VM do Colab. Use o lab QEMU
  (`scripts/qemu_ternary_lab.sh`, kernel 6.8 + initramfs BusyBox) para validar
  o shim, ou paths simulados para o servidor.
- O servidor é control plane: não substitui o `llama-server`, não faz QC4/quant
  e não assume 15 faces do Gemma. Para Qwen3-8B, dims/layers vêm do GGUF/upstream.
- `/erika/activations` espera NPZ com chave `vectors` (formato `np.savez` do
  Erika). O leitor Rust `vendor/kernel/erika_host` (não commitado nesta etapa)
  lê `vectors.npy` dentro de NPZ; os dois formatos não são idênticos — padronize
  antes de misturar.
- O servidor é control plane: não substitui o `llama-server`, não faz QC4/quant
  e não assume 15 faces do Gemma. Para Qwen3-8B, dims/layers vêm do GGUF/upstream.

## Correções/read-only (2026-12-10)

- Corrigido o faltante de `numpy` em `server/erika_server.py`: `/erika/affect`,
  `/erika/motor` e `/erika/activations?vectors=1` agora funcionam com NPZ
  (antes 500 `NameError` quando existia captura). Sem numpy, retornam 503
  explícito.
- Corrigido `mtime` em `/erika/activations` para `stat().st_mtime` (antes
  `time.time()`), permitindo ordenar/polling real.
- `/erika/steer/status` agora distingue estado inválido/corrupt
  (`ok:false`, `source:"corrupt"`, `active:null`) de ausente
  (`ok:true`, `active:false`, `source:"none"`), em vez de engolir JSON
  corrompido como "sem steering".
- `/erika/activations` reporta `empty:true` quando o diretório existe e não
  tem NPZ, e `no_data` quando o diretório não existe; contrato explícito.
- Adicionados `/erika/status` (read-only) e `/machine/state` (read-only);
  `/machine/ternary` mantém comportamento de compatibilidade persistindo por
  padrão, com `?persist=false` read-only. O auditor usa
  `/machine/state`/`?persist=false` e não chama o default que persiste.
- `scripts/audit_activity_readiness.py` + `scripts/audit_erika_activity.sh`
  reutilizam `server.erika_status.build_status`, checam bancos/NULL/erros/
  skipped/staleness/constantes/cycles/ativações/steer e fazem probes HTTP
  somente em endpoints read-only; saídas JSON/MD 0600 e exit 0/1/2/3. Ver
  `docs/ERIKA_ACTIVITY_READINESS.md`.

## 8. Próximos passos sugeridos

1. Padronizar o formato de captura (`vectors` em NPZ vs `vectors.npy` em NPZ).
2. Adicionar `/erika/steer/load` leitor/escritor do binário `<iif`+f32 no servidor
   (codec já concebido; não implementado aqui).
3. Ligar swap/reload do upstream ao `machine_ternary` (histerese 0.90/0.75,
   nunca evict sob carga) — adaptando `swap_scheduler.py`.
4. Supervisor/continuidade em Colab (systemd ausente): `scripts/omni_supervisor.sh`
   adaptado, com circuit breaker e snapshot JSON.
5. Testes de carga por tier (L4 vs A100) com o mesmo modelo/ctx, medindo
   tok/s, VRAM e desgaste; usar o envelope para comparar carga normal vs crítica.
