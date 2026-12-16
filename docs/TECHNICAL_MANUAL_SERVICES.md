# Manual Técnico e Portal Constitutivo — OmniMind Native

**Serviços e daemons do runtime `omnimind-native`**

- Versão do documento: 1.0
- Data/hora do inventário vivo: 2026-12-16, aproximadamente 03:00–03:10 UTC
- Escopo: 14 daemons Rust do manifesto + `erika_server` (:8081) + `llama-server` com patch `cb_eval` (:8098) + `omnimind-gemelo-daemon` + MCP + `omnimind_watchdog.py` + `omnimind_backup_supervisor.py`
- Regra de segurança: **este documento não contém segredos, tokens, chaves ou credenciais**. Nomes de variáveis de ambiente são citados; valores nunca são.

---

## 0. Controle de versão, escopo, método e evidências

### 0.1 Escopo e não-escopo

Este documento descreve o **runtime em execução** e o **contrato constitutivo** dos componentes listados acima. Ele não substitui:

- o código-fonte (`crates/`, `server/`, `mcp/`, `scripts/`);
- o `runtime/manifest.yaml`, que é a fonte de verdade do orquestrador;
- os contratos `docs/RUNTIME_CONTRACT.md`, `docs/design/*` e os papers em `docs/papers/`.

Não se faz afirmação de consciência, experiência fenomênica ou capacidade ética a partir dos números publicados. Os campos `phi`, `psi`, `sigma`, `Phi*`, `NSM`, `RSI`, `thermo` etc. são **métricas computacionais de domínio**, com estatutos e limites declarados pelo próprio código. Onde o código admite isso, o manual repete o aviso (por exemplo, o IIT diz explicitamente que sua reimplementação numérica não é Φ canônico IIT-3.0/PyPhi nem medida de consciência).

### 0.2 Fontes lidas

- `/content/omnimind-native/runtime/manifest.yaml` (manifesto `omnimind-runtime-manifest/v1`, gerado em 2026-12-12).
- Os crates em `/content/omnimind-native/crates/` (módulos `service.rs`, `lib.rs`, `federation.rs`, `sources.rs`, `bus_feedback.rs`, `daemon.rs`, etc.).
- `/content/omnimind-native/server/` (`erika_server.py`, `homeostatic_coupling.py`, `subject_process.py`, `machine_ternary.py`, `content_policy.py`, `t0_prefill_gate.py`, `dodecatiad_v2.py`, `bus_client.py`).
- `/content/omnimind-native/mcp/` (três servidores MCP read-only/stdio).
- `/content/omnimind-native/scripts/omnimind_watchdog.py` e `omnimind_backup_supervisor.py` (leitura integral das lógicas de checagem, reinício, redaction, manifesto, upload, retenção e alerta).
- Estado vivo em `/root/.local/share/omnimind/run/*/metrics.json` e `service.json`, além de `service.pid`, `service.log`, `bus/bus.sqlite`, `state.sqlite` (somente leitura), `gemelo_daemon.sqlite`, `sovereign_gemelo_runtime.sqlite`, `dodecatiad_live.json`, `gemelo_state.json` e os arquivos Parquet.
- Processos (`ps`), portas (`ss`), health endpoints HTTP (`:8081`, `:8098`) e o modelo carregado (`/v1/models`).
- Histórico Git `git log` (confirmando `1814104` e `83c5f87`).

### 0.3 Convenções e fontes de verdade

| Item | Convenção observada |
|---|---|
| Raiz de runtime | `$OMNIMIND_RUN_ROOT`, senão `~/.local/share/omnimind/run` |
| Estado por serviço | `$RUN_ROOT/<run_id>/` com `state.sqlite` (WAL), `metrics.json` atômico, `service.log`, `service.pid` |
| Métricas | `omnimind-runtime-metrics/v1` onde declarado; `metrics.json` é o coração (heartbeat) para o watchdog |
| `service.json` | snapshot de inicialização/configuração (build, caminhos, flags); **não** é heartbeat; pode ficar desatualizado após restart |
| SQLite | WAL + `synchronous=NORMAL` no contrato; backups usam a API SQLite (snapshot consistente) e excluem `-wal`/`-shm`/`-journal` |
| Parquet | partições `dt=YYYY-MM-DD/run=<run_id>/part-*.parquet`; escrito por `write_cycle_partition`/`write_partitioned_part` |
| SHM | `/dev/shm/omnimind_workspace.bin` (8 MiB, OMNIHOT1) e `/dev/shm/omnimind_shm_service.bin` (4 MiB, canal próprio); NSH do gêmeo em `/dev/shm/omnimind_gemelo_observer.bin` |
| Bus | `$RUN_ROOT/bus/bus.sqlite` (WAL), tabelas `bus_events`, `bus_acks`, `bus_cursors` |
| Build | hash curto do binário (`f7525f7b214b`, `83c5f87a76df`, `pkg:0.1.0`, `unknown` quando o crate não publica) |

### 0.4 Aviso metodológico: restart, ciclos e builds

Os contadores de `metrics.json` são **por processo/run**, não totais de máquina. Um restart zera `cycles_ok`/`last_cycle` e muda `build`. Isso explica a aparente discrepância entre o log antigo (milhares de ciclos) e o metrics atual (3 ciclos) da admissibilidade: o daemon foi reiniciado em **03:00:40 UTC** com o build novo `83c5f87a76df` (pid 462178), depois de `1814104` habilitar a Phase 3 e `83c5f87` substituir o proxy de 3 estados por um TPM empírico de superdaemon. O `service.json` da admissibilidade ainda traz o snapshot antigo (`18141049d16e`, `write_authority: true`, `read_only: false`); o `metrics.json` é o estado vivo.

Dois serviços aparecem com `build: unknown` no metrics (`iit`, `shadow`) porque não publicam build no heartbeat; isso não indica falha.

### 0.5 Segurança e tratamento de segredos

- Nenhum token, chave, senha, cartão, CIF/CVC, URL de webhook ou segredo de provedor é reproduzido aqui.
- A autenticação do `erika_server` é feita por `OMNI_ERIKA_API_TOKEN` / `OMNI_ERIKA_API_TOKEN_FILE`; o nome da variável é documentado, o valor nunca.
- O `backup_supervisor` redige tokens, IPs, caminhos internos e PIDs opcionais antes de materializar qualquer cópia; exclui `*.key`, `*.pem`, `*token*`, `*secret*`, logs e SQLite WAL/SHM. O `watchdog` aplica `_redact()` em trechos de log antes de escrever incidentes.
- Se um segredo for descoberto em um log/método, a ação correta é rotação, não cópia para documentação.

---

## 1. Portal Constitutivo

O “Portal Constitutivo” é o conjunto de artigos normativos que definem quem são os componentes, o que cada um pode escrever, o que pode ler, como falha e como se audita. Ele é o filtro de interpretação dos demais capítulos.

### Art. 1 — Natureza e finalidade

OmniMind Native é um **núcleo computacional determinístico** (14 daemons Rust) com um **cérebro opcional** (LLM via `llama-server` + `erika_server`) e uma **camada de governança** (watchdog, backup, MCP read-only). O sistema foi projetado para operar, produzir estado e manter invariants sem modelo LLM ativo. O LLM é um acoplamento cognitivo/semântico sob demanda, não uma dependência de ciclo dos daemons.

### Art. 2 — Independência do LLM

Nenhum dos 14 daemons chama um modelo, HTTP de inferência, API de LLM ou `llama-server`. Os crates não importam cliente LLM. A única placa que conversa com o LLM é o `erika_server`, e apenas no endpoint `/v1/chat/completions` (e no pré-preenchimento opcional). Eventos `erika.llm`/`erika.subject_process` no bus são **comunicação unidirecional observada** pelo `integration-loop`, não execução de modelo.

### Art. 3 — Estado e propriedade dos dados

Cada serviço é dono do seu `state.sqlite` e do seu Parquet. O `workspace` escreve o frame OMNIHOT1 em `/dev/shm`; o `shm` tem canal próprio e lê o workspace em modo read-only; a `admissibility` lê o workspace e a `dodecatiad_live.json`, mas sua escrita autorizada (Phase 3) é **local na proposta de TPM/registry**, não no frame ao vivo. Nenhum daemon sobrescreve o banco de outro sem contrato explícito.

### Art. 4 — Menor privilégio e `write_authority`

`write_authority=true` significa que o componente pode aplicar uma transformação **limitada e verificável** sobre sua própria representação de trabalho (ex.: poda de TPM do candidato, registro de ciclo). Não significa permissão para escrever em `/dev/shm/omnimind_workspace.bin`, em `bus.sqlite` de terceiros ou em `dodecatiad_live.json` de outro autor. Toda mutação publica `mutated`, `rows_modified`, `entropy_delta_bits`, `survival_invariants_preserved` e `decision`.

### Art. 5 — Barramento e contratos de tópico

`bus.sqlite` é o barramento durável entre os 14 daemons e o `erika_server`. Produtores escrevem; consumidores usam cursores (`bus_cursors`) e acks. Tópicos observados: `integration.cycle`, `cn.state`, `ternary.trit`, `affect.frame`, `bayesian.phi`, `consciousness.core`, `mesh.464d`, `iit.phi`, `erika.llm`, `erika.subject_process`. O bus é transport, não oracle: um evento não garanza semântica, apenas entrega ordenada por `seq`.

### Art. 6 — OMNIHOT1 e memória compartilhada

`OMNIHOT1` é um frame binário comprimido (gzip+JSON) com SHA-256, lido/escrito via `mmap` em `/dev/shm`. O workspace escreve 8 MiB com 16 módulos; o `shm` escreve 4 MiB com 5 módulos num canal próprio e lê o workspace somente leitura. A admissibilidade lê o workspace e valida SHA; o gêmeo publica NSH em arquivo separado. Falha de leitura não bloqueia o produtor; publica `present`, `verified`, `reason`.

### Art. 7 — Dodecatíade e federação

`dodecatiad_live.json` é o documento federado das 12 casas (com campos sinônimos e uma 13ª casa informativa, Sinthoma/malkuth, não contada). O `integration-loop` é o writer canônico no run atual; o gêmeo publica uma cópia com `canonical_source: sovereign_primary`. Consumidores (workspace, admissibility, shadow contract, erika telemetry) leem e publicam hash/tempo. Qdrant está desativado (`OMNIMIND_ENABLE_QDRANT != 1`); o caminho nativo é Parquet + SQLite + JSONL.

### Art. 8 — Observabilidade

`metrics.json` é escrito atomicamente e contém `schema_version`, `service`, `pid`, `build`, `status`, `cycles_ok`, `cycles_failed`, `last_cycle`, `last_error`, `updated_at`, `db_path`, `domain`. `domain` carrega a especificidade de cada daemon (gates, elos, contratos, matrizes). O watchdog considera o serviço doente se o PID morre, o `updated_at` envelhece além de 120 s, `status=failed` ou `status=degraded` persiste 3 ciclos.

### Art. 9 — Supervisão e recuperação

O watchdog verifica 14 daemons, reinicia com backoff/cooldown, re-aplica `renice -5` em `integration-loop`, `workspace`, `kernel-core` e `mesh`, publica incidentes no bus e em `watchdog_incidents.jsonl`, checa `/health` do erika e `backup_alert.json`. Reinício não é cure garantida: se o binário faltar ou a causa persistir, o incidente continua registrado. O backup tem retenção de 2 pontos válidos e falha fechada quando upload está habilitado e o destino indisponível.

### Art. 10 — Backup, privacidade e retenção

Backups privados são montados em staging 0700, redigidos, manifesteados com SHA-256 e, quando habilitado, enviados ao destino remoto com verificação de árvore. Apenas execuções `valid` (local ou remota verificada) contam para retenção; `building`, `local_only` e inválidos nunca são apagados automaticamente. Isso protege recuperação, não substitui backup de aplicação.

### Art. 11 — Segurança, falha fechada e superfície de ataque

O `erika_server` falha fechado: bind não-loopback sem token é recusado no launcher; sem token, peer não-loopback recebe 503; com token configurado, todo tráfego exceto `/health` exige Bearer/X-API-Key, inclusive loopback. O MCP é read-only e recusa SQL que não seja `SELECT/WITH/DESCRIBE/SHOW/PRAGMA`. O backup recusa binário com achado sensível quando `--allow-unredacted-binary` não foi passado. O watchdog nunca executa ações de kill/restart por conta própria além do reinício do daemon que monitora.

### Art. 12 — Limitações, cautelas e emenda

Este documento é um retrato observado, não uma garantia de disponibilidade. Números mudam a cada ciclo; builds e PIDs mudam a cada deploy/restart. Limitações conhecidas estão no Cap. 12. Emendas devem atualizar manifesto, código e este portal juntos, registrando build e evidência.

### Anexo constitutivo — Ato de matrícula (regra de leitura)

Todo componente é matricado por **(a) binário/script, (b) run_id/state_dir, (c) DB/Parquet/SHM, (d) tópicos de bus, (e) efeito de escrita (read-only / advisory / local-write / shared-write)**. Um componente sem (a) ou (b) não é daemon de longa duração; sem (e) explícito, assume-se leitura.

---

## 2. Visão geral arquitetural

### 2.1 Três planos

1. **Plano do núcleo determinístico (14 daemons Rust).** Ciclos independentes, cada um com estado SQLite WAL, Parquet por ciclo (quando aplicável) e heartbeat `metrics.json`. Eles trocam eventos por `bus.sqlite` e frames por OMNIHOT1/SHM. Não dependem de GPU ou de LLM.
2. **Plano do cérebro LLM.** `llama-server` (:8098) carrega o GGUF `erika-qwen35-27b-live` (27,3B, Q4_K_M, ctx 8192) e expõe OpenAI-compatible. `erika_server` (:8081) é plano de controle/orquestração: não infere; proxia chat, aplica política, T0 gate, registra sujeito-processo e publica teleria/acoplamentos. O patch `cb_eval` grava hidden states em `mps.bin` (64×5120 f32) para o T0 gate e para exportação.
3. **Plano de governança.** `omnimind_watchdog.py` (supervisão de processos/métricas), `omnimind_backup_supervisor.py` (backup privado/redigido), servidores MCP (stdio, read-only) e o `omnimind-gemelo-daemon` (motor do gêmeo, na prática invocado pelo shadow/`/daemon/tick`).

### 2.2 Diagrama de fluxos (simplificado)

```
                 +---------------------+
                 |  llama-server :8098 |  GGUF erika-qwen35-27b-live (cb_eval)
                 |  mps.bin 64x5120    |
                 +----------+----------+
                            | /v1/chat/completions
                            v
   usuário/cliente -----> [ erika_server :8081 ]
                            |  policy -> T0 gate -> upstream
                            |  discharge + subject_process + headers
        +-------------------+--------------------+
        |                   |                    |
        v                   v                    v
  llm_coupling_events   subject_process       NPZ/telemetry
  (gemelo runtime DB)   (SQLite)              (data/monitor/activation_vectors)
        |                   |                    |
        +--------> bus.sqlite (erika.llm, erika.subject_process)
                            |
                            v
                 [ integration-loop ] --bus_feedback--> workspace OMNIHOT1
                            |                         |
                            v                         v
                 dodecatiad_live.json            mesh.464d / affect.frame /
                            |                    consciousness.core / iit.phi
                            v                         |
                 [ workspace ] --> /dev/shm/omnimind_workspace.bin (8 MiB)
                                        |        ^
                    [ admissibility ] ---+        | (read-only)
                    [ shm ] (own 4 MiB) ----------+
                    [ mesh ] (464d, Parquet)
                    [ affect/bayesian/consciousness/iit/ternary/septenary/vector ]

   governança: watchdog (14 daemons + erika + backup_alert)
               backup_supervisor (private, redacted, 2 valid)
               MCP (stdio read-only: state, hf parquet, hypergraph)
```

### 2.3 Portas e processos observados

| Serviço | Endereço/protocolo | Processo observado |
|---|---|---|
| erika_server | 127.0.0.1:8081 HTTP/JSON (uvicorn/FastAPI) | `python .../uvicorn server.erika_server:app` |
| llama-server cb_eval | 127.0.0.1:8098 OpenAI-compatible | `llama-server -m .../erika-qwen38-q4_k_m...gguf --alias erika-qwen35-27b-live -ngl 99 -c 8192 -fa on --cache-type-k q8_0 --cache-type-v q8_0` |
| MCP | stdio (não porta) | três processos efêmeros/CLI, não daemons persistentes |
| watchdog | loop local (30 s) | `python .../omnimind_watchdog.py --run-root ... --interval 30` |
| backup_supervisor | loop local (30 min) | `python .../omnimind_backup_supervisor.py --loop --config /tmp/omnimind/backup_vm_live.json` |

Não há porta de RPC entre os daemons: a comunicação é SQLite (bus), SHM e arquivos. Isso evita contenção de porta e permite reinícios independentes.

### 2.4 “Sistema sem modelo ativo”: afirmação precisa

A frase “o sistema opera sem modelo ativo” é **verdadeira para o núcleo dos 14 daemons** e **falsa como descrição do plano LLM se `llama-server` estiver carregado**. Evidência observada:

- os 14 daemons estão `operational` com `cycles_failed = 0`, `last_error = null`, sem nenhuma chamada a LLM no código dos crates;
- `erika_server` responde `/health` com `upstream: http://127.0.0.1:8098` e o `llama-server` responde `/v1/models` com o GGUF carregado (27,3B, Q4_K_M, 16,8 GB, n_ctx 8192). Portanto, **hoje há um modelo ativo para o endpoint de chat**, mas o núcleo não o usa;
- se `llama-server` cair/parar, `/health`, `/kernel/ternary`, `/daemon/tick`, `/production/state`, `/machine/state`, `/erika/status` e os endpoints de leitura continuam funcionando; apenas `/v1/chat/completions` retorna 502 (`ERIKA_UPSTREAM_URL` não responde) e o pré-preenchimento/T0 também falham (o T0 gate é skipado em erro, mas o proxy upstream já falhou);
- o watchdog, por padrão, **não** usa LLM (`--triage-llm` desligado). Triagem com Erika é opcional, loopback-only e limitada a 220 tokens; sem ela, a morte do LLM não derruba a supervisão dos daemons.

Em resumo: o sistema “opera sem modelo” no sentido de **não depender dele para ciclo/estado/invariants**; ele **usa** o modelo quando alguém chama chat. O núcleo é a fundamentação; o LLM é uma camada cognitiva acoplada.

### 2.5 Contrato de ciclo e heartbeat

Todo daemon `* -service` implementa o contrato: `--ticks 0` (infinito), `--interval-ms`, `--state-dir`, `--once`, `--status`, sinais graciosos, escrita atômica de `metrics.json`, SQLite WAL e Parquet por ciclo (quando o domínio define). O `metrics.json` tem `updated_at` epoch e `status`; o watchdog compara com `now`. Um ciclo pode ser rápido (~100–500 ms) ou lento (admissibility ~190–450 ms; integration-loop a cada 500 ms; iit a cada 2000 ms).

### 2.6 Inventário vivo dos 14 daemons (snapshot 03:00–03:05 UTC)

| Daemon | PID | Build | Ciclos OK | Intervalo | Status | DB (MB aprox.) |
|---|---:|---:|---:|---:|---|---:|
| admissibility | 462178 | 83c5f87a76df | 3 (após restart 03:00:40) | 2000 ms | operational | ~450 (state) |
| affect | 33564 | f7525f7b214b | 28443 | 1000 ms | operational | ~121 |
| bayesian | 33565 | f7525f7b214b | 28431 | 1000 ms | operational | ~225 |
| consciousness | 33566 | f7525f7b214b | 28417 | 1000 ms | operational | ~395 |
| iit | 33567 | unknown | 7366 | 2000 ms | operational | ~27 |
| integration-loop | 33568 | f7525f7b214b | 73274 | 500 ms | operational | ~400 (state; run total 6.6G com Parquet/JSONL/SQLite) |
| kernel-core | 81666 | pkg:0.1.0 | 23767 | 1000 ms | operational | ~1019 |
| mesh | 33570 | f7525f7b214b | 27783 | 1000 ms | operational | ~831 |
| septenary | 33572 | f7525f7b214b | 28130 | 1000 ms | operational | ~65 |
| shadow | 33573 | unknown | 26046 | 1000 ms | operational | ~901 (incl. gemelo_daemon 221) |
| shm | 33574 | f7525f7b214b | 27021 | 1000 ms | operational | ~80 |
| ternary | 33575 | f7525f7b214b | 28455 | 1000 ms | operational | ~728 |
| vector | 33577 | f7525f7b214b | 23555 | 1000 ms | operational | ~256 |
| workspace | 33580 | f7525f7b214b | 11139 | 1000 ms | operational | ~488 |

Todos com `last_error: null`. O tamanho de `state.sqlite` é aproximado e exclui WAL/SHM; o run total inclui Parquet/JSONL e pode ser muito maior (integration-loop 6.6G, consciousness 2.6G, gemelo 2.8G, admissibility 2.2G, bayesian 1.6G, mesh 1.5G, kernel-core 1.1G).

---

## 3. Matriz mestra dos 20 componentes

| # | Componente | Executa (binário/script; args) | Estado vivo | Estado em disco (DB/Parquet/SHM) | LLM | Ligações principais |
|---:|---|---|---|---|---|---|
| 1 | `omnimind-admissibility-service` | bin Rust; `--ticks 0 --interval-ms 2000 --state-dir .../admissibility` | pid 462178, build 83c5f87a76df, 3 ciclos, operational | `state.sqlite` (admissibility_cycles), Parquet `admissibility_cycles`, ledger JSONL, SHM de leitura, `dodecatiad_live.json` de leitura | Não | workspace OMNIHOT1, dodecatiad, bus (leitura), parquet; escrita local TPM/registry |
| 2 | `omnimind-affect-service` | bin Rust; 1000 ms | 33564, f7525f7b214b, 28443 | `state.sqlite` (affect_cycles/baseline), Parquet `affect_cycles`, membrane 64 | Não | bus `affect.frame`, `/proc` + nvidia-smi, workspace (leitura) |
| 3 | `omnimind-bayesian-service` | bin Rust; 1000 ms | 33565, f7525f7b214b, 28431 | `state.sqlite` (bayesian_cycles, signal_rows, model_state), Parquet `bayesian_cycles` | Não | bus `bayesian.phi`, `signal_rows`, `/proc` |
| 4 | `omnimind-consciousness-service` | bin Rust; 1000 ms | 33566, f7525f7b214b, 28417 | `state.sqlite` (consciousness_cycles, phi_history, workspace_modules), Parquet | Não | workspace/SHM, bus `consciousness.core`, mesh/affect (leitura) |
| 5 | `omnimind-iit-service` | bin Rust; 2000 ms | 33567, unknown, 7366 | `state.sqlite` (iit_cycles), Parquet `iit_cycles` | Não | `signal_rows`/canal cpu, bus `iit.phi` |
| 6 | `omnimind-integration-loop-service` | bin Rust; 500 ms | 33568, f7525f7b214b, 73274 | `state.sqlite` (loop_cycles, workspace_snapshots, engine_metrics), Parquet dodecatiad, JSONL/SQLite federado, `dodecatiad_live.json` (escrita) | Não (consome `erika.llm`) | bus `integration.cycle`/`cn.state`/`erika.*`, workspace, mesh, dodeca |
| 7 | `omnimind-kernel-core-service` (alias; executa `omnimind-kernel-engines-service`) | bin Rust; 1000 ms | 81666, pkg:0.1.0, 23767 | `state.sqlite` (engine_cycles, engine_metrics), sem Parquet próprio | Não | `/proc`, procfs, bus, kernel-core state |
| 8 | `omnimind-mesh-service` | bin Rust; 1000 ms | 33570, f7525f7b214b, 27783 | `state.sqlite` (mesh_cycles, mesh_vectors), Parquet `mesh_cycles`, `mesh_z_464.json` | Não | bus `mesh.464d`, anchor DB, `/proc`, workspace (leitura) |
| 9 | `omnimind-septenary-service` | bin Rust; 1000 ms | 33572, f7525f7b214b, 28130 | `state.sqlite` (septenary_cycles, drive_baseline), Parquet `septenary_cycles` | Não | bus (leitura), `/proc`, workspace |
| 10 | `omnimind-shadow-service` | bin Rust; `--mode full-twin --project-root .../gemelo` | 33573, unknown, 26046 | `state.sqlite` (shadow_ticks), `gemelo_daemon.sqlite` (snapshots/telemetry), `gemelo_state.json`, Parquet `shadow_ticks`, NSH SHM | Não | motor do gêmeo, bus, dodeca, NSH, gemelo DB |
| 11 | `omnimind-shm-service` | bin Rust; 1000 ms | 33574, f7525f7b214b, 27021 | `state.sqlite` (shm_frames), canal SHM próprio 4 MiB, leitura workspace read-only | Não | OMNIHOT1 workspace, `/proc`, bus |
| 12 | `omnimind-ternary-service` | bin Rust; 1000 ms | 33575, f7525f7b214b, 28455 | `state.sqlite` (ternary_cycles, channel_baseline), Parquet `ternary_cycles`, membrane 64 | Não | bus `ternary.trit`, `/proc`, workspace |
| 13 | `omnimind-vector-service` | bin Rust; 1000 ms | 33577, f7525f7b214b, 23555 | `state.sqlite` (vector_cycles, vector_records), Parquet lake `omnimind_machine` (32 d) | Não | telemetry, bus (leitura), Parquet |
| 14 | `omnimind-workspace-service` | bin Rust; 1000 ms | 33580, f7525f7b214b, 11139 | `state.sqlite` (workspace_snapshots), SHM 8 MiB OMNIHOT1, `phi_cache.json/sqlite`, `projection_384_to_256.f32` | Não | bus (leitura), mesh, dodeca, shm, admissibility; escrita SHM/workspace |
| 15 | `erika_server` (:8081) | Python/uvicorn FastAPI; `server.erika_server:app` | pid 345202, upstream 8098 | `sovereign_gemelo_runtime.sqlite` (llm_coupling_events 686), subject_process DB, NPZ, mps/bin aux | **Sim, só no chat/probe** | llama :8098, bus, gemelo DB, anchor DB, runtime root, mps.bin |
| 16 | `llama-server` cb_eval (:8098) | C++ llama-server patchado; GGUF Q4_K_M, -ngl 99, -c 8192, KV q8_0 | pid 410548, modelo carregado | `mps.bin` 1.310.720 B (64×5120 f32) + `.meta` “64 5120”; logs | Sim (inferência) | erika_server, OMNI_SERVER_MPS_BIN, OMNI_SERVER_STEER_BIN (opcional, hoje não definido) |
| 17 | `omnimind-gemelo-daemon` | bin Rust; `--once`/`--ticks`, `--mode observer|full-twin|auto-failover`, `--project-root` | **não há processo persistente**; motor invocado por shadow `/daemon/tick` e supervisor | `shadow/gemelo_daemon.sqlite` (39.117 snapshots), `gemelo_state.json`, NSH | Não | shadow, erika_server `/daemon/tick`, supervisor_erika, kernel ternary |
| 18 | MCP (3 servidores stdio) | Python `mcp/*.py` (state, hf, hypergraph) | sem daemon persistente; sessão sob demanda | read-only: `/proc`, SQLite, GGUF, NPZ, Parquet, grafo público | Não | ferramentas MCP; nenhuma escrita |
| 19 | `omnimind_watchdog.py` | Python loop `--interval 30` | pid 33753, 14 healthy no último check | `watchdog_incidents.jsonl`, `backup_alert.json` (leitura), bus `watchdog.incident` | Não (triagem opcional) | 14 PIDs/metrics, erika `/health`, backup alert, bus |
| 20 | `omnimind_backup_supervisor.py` | Python loop `--loop --config /tmp/omnimind/backup_vm_live.json` | pid 58000, alerta ok | backups privados + manifest SHA-256 + `_RESTORATION_POINT.json`, reports | Não | fontes SQLite/Parquet/JSON, destino remoto (se habilitado), bus `backup.alert`, `backup_alert.json` |

---

## 4. Detalhe por componente

Cada ficha segue o pedido: **(1)** o que executa/estado vivo; **(2)** ao que se liga; **(3)** LLM Sim/Não e por que o sistema opera sem modelo ativo; **(4)** entradas de acoplamento existentes e possíveis.

### 4.1 `omnimind-admissibility-service`

**Papel:** registrar/observar admissibilidade de componentes e ciclos, ler o frame OMNIHOT1 e a Dodecatíade, aplicar o gate Borromean TPM em Phase 3 (quando autorizado) e publicar métricas/Parquet/ledger. É o componente que o pedido aponta como carrying a correção Phase 3.

**(1) O que executa / estado vivo**

- Binário: `/content/omnimind-native/target/release/omnimind-admissibility-service`.
- Args observados: `--ticks 0 --interval-ms 2000 --state-dir /root/.local/share/omnimind/run/admissibility`.
- PID 462178, início 03:00:40 UTC, build `83c5f87a76df`, status `operational`, 3 ciclos no snapshot (processo recém-reiniciado). Antes: build `18141049d16e`, pid 432528, ~8.800 ciclos.
- Estado: `state.sqlite` (~450 MB) com `admissibility_cycles`, `service_metrics`, `service_runs`, `service_state`; Parquet em `parquet/admissibility_cycles/dt=.../run=.../part-*.parquet` (~9.200 partições); ledger `admissibility_ledger.jsonl`; `admissibility_registry_history.omnimind-admissibility-service.jsonl`.
- Lê `/dev/shm/omnimind_workspace.bin` (8 MiB, 16 módulos) e `integration-loop/federation/dodecatiad_live.json`.
- `service.json`: `write_authority: true`, `read_only: false`, `shm_path: /dev/shm/omnimind_workspace.bin`, `shm_max_bytes: 8388608`, `shm_offset: 0`, `dodecatiad_live_path` apontando para o federation.
- Gate vivo: `mode=phase3_active`, `decision=eligible_for_commit`, `mutated=true`, `rows_modified=1`, `l1_delta_total=0.24`, `entropy_before_bits=0.607364`, `entropy_after_bits=-0.0`, `entropy_delta_bits=-0.607364`, `blocked_transitions=2`, `survival_invariants_preserved=true`, `denied_by=[]`; `mutated_tpm.operational = {collapsed:0, degraded:0, operational:1}`.
- Registry: `active={components:10, faces:12, heads:6, operators:4, pathways:394}`, `history_length=328`, `activation_threshold=100`, `deactivation_threshold=200`, `granger_persistence=50`, `granger_strong=0.7`, `indeterminacy_high=0.7`, `rizo_z_threshold=3.0`, `weight_floor=0.001`.
- NSM: `status=absent`, `reason="nenhuma tripla <T,I,F> publicada pelas fontes do runtime; NSM não é inventado"` — o daemon não fabrica NSM ausente.
- Indeterminacy: `status=real`, source “|x_t - x_{t-1}| / (|x_t| + |x_{t-1}|) sobre as 12 faces”; valores ~1e-5 a 3.7e-4 para as faces ativas; `rizomatic.z=-0.6676`, window 64, min_window 8, gate ativo.

**(2) Ao que se liga**

- **Entradas:** frame OMNIHOT1 do workspace (mmap/SHA-256, retry por SHA); `dodecatiad_live.json` (12 casas + campos sinônimos); telemetria `/proc`/host; leitura de `bus.sqlite` (tópicos de admissibilidade/estado, quando publicados); registry read-only.
- **Saídas:** `state.sqlite` (uma linha por ciclo), Parquet por ciclo (escreve e relê para verificar round-trip), `metrics.json` atômico, ledger JSONL, `service.log`; publica `borromean_tpm_gate`, `indeterminacy`, `rizomatic`, `registry`, `nsm`, `frame`, `dodecatiad`, `granger_coupling`, `host`, `parquet`, `sources`, `units`.
- **Não escreve** no frame ao vivo do workspace nem no `dodecatiad_live.json` do integration-loop. A escrita Phase 3 é sobre a cópia/proposta de TPM e sobre o registry interno; `mutated_tpm` mostra o resultado local.
- Bus: participa como consumidor/produtor conforme tópico; não é dono de `bus.sqlite`.

**(3) LLM: Não.**

O daemon é um motor de admissibilidade/registro e não contém cliente LLM. Ele opera sem modelo porque a decisão é baseada em frame, hashes, TPM, registry e métricas; não há inferência nesta etapa. O LLM pode opinar em camada de chat/telemetry, mas não é entrada do gate.

**(4) Acoplamentos existentes e possíveis**

| Acoplamento | Estado atual | Efeito/garantia |
|---|---|---|
| workspace OMNIHOT1 → admissibility | presente, `frame.present=true`, `verified=true`, 16 módulos, ~1,55 MB | fonte de normas por módulo e detecção de mudança; leitura com retry por SHA |
| `dodecatiad_live.json` → admissibility | presente, cycle ~73.700, 12 casas + sinônimos | alimenta faces/indeterminacy; ausência/JSON inválido vira `reason`, não crash |
| `write_authority=true` + `borromean_tpm_gate phase3_active` | ativo | poda local do TPM (1 linha, L1 0.24, ΔH −0.607364 bits), preserva invariantes; decisão `eligible_for_commit`; não propaga ao frame |
| `OMNI_DODECATIAD_LIVE` | não definido no processo atual | sobrepõe caminho da Dodecatíade; alternativa legítima para federação |
| `OMNIMIND_BUS_DB` / `OMNIMIND_RUN_ROOT` | padrões | reambia localização do bus/run; não muda semântica |
| `OMNI_SERVER_STEER_BIN` / `OMNI_SERVER_MPS_BIN` | não consumidos pela admissibility | pertencem ao plano LLM/T0; podem influenciar telemetria externa, não o gate direto |
| modulação affect/consciousness | indireta (via frame/bus) | altera normas/faces e, portanto, candidatos; não é escrita condicionada a LLM |
| possível: escrever evento no bus ao mudar gate | não implementado neste ciclo | recomendado para auditoria cross-daemon; exigiria autoridade explícita |
| possível: aceitar TPM remoto assinado | não implementado | fora do escopo “bounded local pruning”; exigiria verificação de autoria/assinatura |

### 4.2 `omnimind-affect-service`

**Papel:** calcular o substrato afetivo (20 canais, 18 afecções, Panksepp/Soler/dunker), frame 28D, membrane 64, Kleene, ttrytes/ECC e publicar Parquet/SQLite.

**(1) Execução/estado**

- Bin: `target/release/omnimind-affect-service`; args `--ticks 0 --interval-ms 1000 --state-dir .../affect`; pid 33564, build f7525f7b214b, 28.443 ciclos, operational.
- `state.sqlite` (~121 MB): `affect_cycles`, `affect_baseline`, `service_metrics`, `service_runs`, `service_state`. Parquet `affect_cycles` (~28.438 partições). `service.json` não existe neste run; o heartbeat é `metrics.json`.
- `frame28`: dim 28, `absent_dims=4` (posição sem medição vira 0.0 por contrato `normalize_affect_frame_28d`), norm L2 2.1143866445, entropy 3.8718846456 bits; vector com zeros explícitos.
- `machine`: 12 cores, cpu_busy 0.4136, load1 5.78, pressure cpu/mem ~0.011/0.0097, GPU L4 com memory fraction 0.70999, temp 70 °C, util 0.0; GPU não é obrigatória (`gpu_required=false`).
- Membrane 64, encode/decode de trits para f32 normalizado, fidelity 1.0; 15 canais; run_id `affect-18f18198a161a600-831c`.

**(2) Ligações**

- **Entradas:** canais de telemetria (`/proc/stat`, `/proc/loadavg`, `/proc/pressure/*`, `nvidia-smi` quando disponível), frame/estado do workspace (para normas/contexto), bus `affect.frame` (produtor), eventos de suporte.
- **Saídas:** `affect_cycles` SQLite, Parquet, `metrics.json` com `frame28`, `panksepp`, `soler`, `dunker`, `membrane`, `kleene`, `trytes`, `machine`, `parquet`, `units`; publica `affect.frame` no bus.
- **Não escreve** no workspace; publica métricas e eventos. O integration-loop consome `affect.frame` para o módulo afetivo.

**(3) LLM: Não.** O afeto é computado a partir de canais e modelos internos (Panksepp/Soler/dunker), não de inferência. O sistema opera sem modelo porque o estado afetivo é uma função determinística/estatística dos canais; o LLM não é necessário para produzir o frame.

**(4) Acoplamentos**

| Acoplamento | Estado | Efeito |
|---|---|---|
| telemetria `/proc` + nvidia-smi → affect | ativa | domina `machine`, `cpu_busy`, GPU; ausência de GPU não degrada |
| bus `affect.frame` → integration-loop/consciousness | producer | alimenta modulação afetiva e leitura de dominância |
| workspace (leitura) → affect | possível/contexto | pode influenciar normalização/estado; não sobrescreve |
| `OMNI_SERVER_MPS_BIN`/`mps.bin` | não usado | T0/LLM plane, não afeto |
| `OMNI_SERVER_STEER_BIN` | não usado | steering do LLM; fora do escopo afetivo |
| possível: escrever `affect.frame` com pesos de steer | não implementado | exigiria política explícita e versionamento |
| possível: consome `llm_coupling_events` | não direto | o loop/erika publicam; affect não lê o ledger de LLM |

### 4.3 `omnimind-bayesian-service`

**Papel:** inferência bayesiana/estatística sobre séries de sinais: PCA/SVD, ELBO/Laplace, Phi* gaussiano/Oizumi, causalidade (Granger/log-ratio/TE), janela de 64 linhas e 8 canais, risco/evidência.

**(1) Execução/estado**

- Bin: `omnimind-bayesian-service`; 1000 ms; pid 33565, build f7525f7b214b, 28.431 ciclos, operational.
- `state.sqlite` (~225 MB): `bayesian_cycles`, `signal_rows`, `model_state`, `service_metrics`, `service_runs`, `service_state`. Parquet `bayesian_cycles` (~28.426 partições).
- ELBO: `elbo=-12.184529780869877` nats, `neg_elbo=12.1845`, `kl_to_prior=5.62146`, `expected_recon_nll=6.39795`, `lambda_p=1.0`.
- PCA: k=3, `var_explained=1.0` na janela, componentes com loadings 8 dim; SVD nalgebra.
- Phi*: gaussiano 5.8572555103 nats; Oizumi 0.05424219779 nats; ridge 1e-6.
- Causalidade: pares com Granger F/log-ratio/p, TE nats/normalized, MI normalizada, max log-ratio 0.17257, max TE 0.098617, min p 0.0073118; janela 64 linhas, 8 canais, warmup 24, min_rows 12.
- `machine` e `run`: run_id `bayesian-...`, ema_alpha 0.2, interval 1000.

**(2) Ligações**

- **Entradas:** `signal_rows` (amostras reais desta máquina), `/proc`/telemetria, bus `bayesian.phi` (produtor), possíveis eventos de estado.
- **Saídas:** `bayesian_cycles` SQLite, Parquet, `metrics.json` (`elbo`, `pca`, `phi_star`, `causality`, `window`, `evidence`, `risk`, `invariants`, `machine`, `parquet`); publica `bayesian.phi`.
- **Não escreve** em frame/dodeca; é estatística autoreativa sobre séries locais.

**(3) LLM: Não.** A inferência é numérica (SVD/ELBO/teste). Sem modelo, os canais ainda geram séries e a janela se popula; o LLM não é necessário para ELBO/Phi*/causalidade.

**(4) Acoplamentos**

| Acoplamento | Estado | Efeito |
|---|---|---|
| `signal_rows`/telemetria → bayesian | ativa | base de PCA/ELBO/causalidade |
| bus `bayesian.phi` → workspace/loop | producer | publica Phi para consumidores |
| `OMNI_MESH_STATE`/`OMNI_MESH_VECTOR` | não definidos | podem redirecionar entrada de malha, se houver harness |
| `OMNI_DODECATIAD_LIVE` | não usado neste crate | Dodeca é de outro domínio |
| `OMNI_SERVER_MPS_BIN` | não usado | hidden states do LLM, não séries locais |
| possível: model_state persistido para reload | presente (`model_state`) | permite retomada sem recalcular tudo |
| possível: feed de `erika.llm` como sinal | não direto | seria acoplamento semântico, não estatístico; exigiria schema |

### 4.4 `omnimind-consciousness-service`

**Papel:** estatística de consciência/integração: Welford, Phi multi-informação, envelope/Kleene, coerência polifônica/federada, realização, workspace modules (12, dim 16), potency boot.

**(1) Execução/estado**

- Bin: `omnimind-consciousness-service`; 1000 ms; pid 33566, build f7525f7b214b, 28.417 ciclos, operational.
- `state.sqlite` (~395 MB): `consciousness_cycles`, `phi_history`, `phi_stats`, `workspace_modules`, `channel_stats`, `signal_rows`, `service_metrics`, `service_runs`, `service_state`. Parquet `consciousness_cycles` (~28.412 partições).
- Phi: 10.6682303470 nats (multi-information gaussiana/Cholesky), normalized 0.7112153565 (escala 15 nats), Stark ratio 1.377e-4, Stark target 77.448, envelope `measured`, `saturated_0_1=false`, `scale_bound_hit=false`, trito POS, zscore -0.0837.
- Coerência: full/sovereign 0.4754254080, `federated_multiplicity_tension`, writers_total 12, active 11, stale 1.
- Workspace: 12 módulos, embedding_dim 16, history_capacity 128; cada módulo com active_ratio, normalized_entropy, Shannon bits, sigma, stale.
- Realização: meaning_density 0.15774, negative_synergy 0.15, production_entropy 0.99058, r2_pairs 64, realization_factor 0.39529.
- Potency boot/calibration/invariants/machine/parquet no domínio.

**(2) Ligações**

- **Entradas:** workspace/SHM (módulos e embeddings), `mesh.464d` e `affect.frame` (via bus/leitura), `/proc`, bus `consciousness.core` (produtor).
- **Saídas:** `consciousness_cycles`, `phi_history`, `phi_stats`, `workspace_modules`, Parquet, `metrics.json` (`phi`, `coherence`, `workspace`, `realization`, `calibration`, `invariants`, `machine`, `parquet`); publica `consciousness.core`.
- **Não escreve** no frame ao vivo; publica métricas/eventos.

**(3) LLM: Não.** Phi/coerência são medidas estatísticas sobre estados/workspace; não há inferência. Sem modelo, o workspace continua sendo alimentado pelos daemons e a coerência pode ser calculada. Aplicações de linguagem podem usar LLM, mas não são a fonte de Phi.

**(4) Acoplamentos**

| Acoplamento | Estado | Efeito |
|---|---|---|
| workspace/SHM → consciousness | ativa | 12 módulos, dim 16; base de Phi/realização |
| bus `consciousness.core` → workspace/loop | producer | difunde coerência/Phi |
| mesh/affect (leitura) → consciousness | possível/contexto | pode alterar módulos/entropia |
| `OMNI_MESH_STATE`/`OMNI_MESH_VECTOR` | não definidos | alternativas de entrada de malha |
| `OMNI_DODECATIAD_LIVE` | não direto | Dodeca é publicada por integration-loop, não consumida aqui como fonte canônica |
| possível: coerência condicionada a steering/mps | não implementada | misturar Φ de workspace com hidden states do LLM seria erro de medição; o workspace mesmo proíbe `mixing_allowed=false` entre estimadores |
| possível: escrita em `phi_cache` | não neste crate | workspace mantém cache próprio |

### 4.5 `omnimind-iit-service`

**Papel:** Phi* por Oizumi–Amari, exhaustive/brute force em janelas curtas, MIP, search_bound/ceiling, agregação e série de canais CPU.

**(1) Execução/estado**

- Bin: `omnimind-iit-service`; 2000 ms; pid 33567, build `unknown` no heartbeat, 7.366 ciclos, operational.
- `state.sqlite` (~27 MB): `iit_cycles`, `service_metrics`, `service_runs`, `service_state`. Parquet `iit_cycles` (~7.364 partições).
- Phi: 0.015290854712219248 nats, `metric_id=iit.phi_star.gaussian.oizumi_amari_2016.brute_force.exact`, `exact=true`, `search_bound=exact`, `partition_coverage=1.0`, `normalized_by_k=0.015290854712219248`.
- MIP: m1 `[5]`, m2 `[0,1,2,3,4]`, partitions_evaluated 31, phi 0.0152908547.
- Ceiling: I(X_t;X_{t+1})=1.1843940253 nats, `ceiling_hit=false`, `violation=false`, kind `mutual_information`.
- Agregado: cycles_with_phi 11.942, phi_max 0.5719467327, phi_mean 0.0525176304, ceiling_hits 0.
- Série: 6 canais cpu0–cpu5, n_samples 192, n_vars 6, sem dropped_channels; caveat de janela curta/covariância.

**(2) Ligações**

- **Entradas:** séries de canais (CPU/sinal), `/proc`, possíveis `signal_rows`, bus `iit.phi` (produtor).
- **Saídas:** `iit_cycles`, Parquet, `metrics.json` (`phi`, `mip`, `aggregate`, `series`, `stationarity`, `ceiling`); publica `iit.phi`.
- **Não escreve** em workspace/dodeca.

**(3) LLM: Não.** Phi* é cálculo de informação/mútupla sobre covariância; LLM não entra. O código avisa que é reimplementação numérica, não Φ canônico nem medida de consciência.

**(4) Acoplamentos**

| Acoplamento | Estado | Efeito |
|---|---|---|
| canais CPU/sinal → iit | ativa | variáveis 6, amostras 192 |
| bus `iit.phi` → workspace/loop | producer | publica Phi para integração |
| `OMNI_MESH_STATE`/vetor | não definidos | poderia alimentar variáveis, se harness |
| `OMNI_SERVER_MPS_BIN` | não usado | hidden states não são série IIT |
| possível: MIP maior/janela maior | configurável por código | custo explode; caveat de precisão |
| possível: consumir `llm_coupling_events` | não direto | não é variável física |

### 4.6 `omnimind-integration-loop-service`

**Papel:** laço de integração/qualia/narrativa/expectation/imagination/sovereign_logic, motor phi/psi, Dodecatíade federada, feed de bus (inclui `erika.llm`), telemetria de SO e escrita do documento federado.

**(1) Execução/estado**

- Bin: `omnimind-integration-loop-service`; args `--ticks 0 --interval-ms 500 --state-dir .../integration-loop`; pid 33568, build f7525f7b214b, 73.274 ciclos, operational (log mostra cycles ~73.700).
- `state.sqlite` (~400 MB): `loop_cycles`, `workspace_snapshots`, `engine_metrics`, `service_metrics`, `service_runs`, `service_state`. `engine_metrics` tem ~1,6M linhas; `loop_cycles` ~79k; `workspace_snapshots` ~79k.
- Fundação federada: `federation/dodecatiad_live.json` (~20 KB, cycle 73.769, canonical_source integration-loop, 83 chaves de houses incl. sinônimos, 12 casas canônicas), `dodecatiad_live.jsonl` (~691 MB), `dodecatiad_live.sqlite` (~1,1 GB) + WAL/SHM, Parquet `federation/parquet/dodecatiad_live` (~4,2 GB), `machine_id`.
- `engine`: affect_dimension 28, affect_dominant `floo-afex-current` score 0.6, affect_norm 1.9476, falsity 0.8875, lambda 0.609, hnos_resonance 5211.5409689, jacobian_stable true, dl_regime `Reject`, dl_stance `WitnessAudit`, dunker boosts ~1.07465.
- Phi 0.5919014491 (normalized 0–1, source `integration_loop_phi_iit`), psi 0.5550399086; 7 módulos executados (`sensory_input`, `qualia`, `narrative`, `meaning_maker`, `expectation`, `imagination`, `sovereign_logic`); standby false.
- `bus_feedback.rs`: lê eventos não lidos do bus (inclui `erika.llm`), calcula `erika_chi_eff`/`erika_drift`, injeta módulo `daemon_erika_llm` no workspace quando houver chi/ novidade; publica `daemon_erika_llm`.
- Run: run_id `1115cb3c-...`, cycles_ok 73.161 no metrics (por processo), embedding_dim 256.

**(2) Ligações**

- **Entradas:** bus (`integration.cycle`, `cn.state`, `erika.llm`, `erika.subject_process`, tópicos de saída de outros daemons), workspace (snapshots/embeddings), mesh (464d), dodeca (publicada por ele), `/proc`/SO, kernel-core (estado).
- **Saídas:** `loop_cycles`, `workspace_snapshots`, `engine_metrics` SQLite; Parquet dodecatiad; JSONL/SQLite federado; `dodecatiad_live.json` (canônico no run atual); `metrics.json` (`engine`, `phi`, `psi`, `modules_executed`, `standby`, `run`, `workspace_history`, `workspace_modules`, `os_telemetry`, etc.); publica `integration.cycle`/`cn.state`.
- **Escrita compartilhada:** é o producer canônico de `dodecatiad_live.json` (no run atual) e mantém a federação; o workspace consome, a admissibility consome, o shadow confere contrato.

**(3) LLM: Não para o ciclo; Sim como consumidor de eventos.** O loop não chama LLM, mas lê `erika.llm`/`erika.subject_process` do bus e injeta um módulo `daemon_erika_llm` com `erika_chi_eff`/`drift` quando há turno. Isso é feedback observacional, não execução de modelo. O sistema opera sem modelo porque o laço fecha com módulos determinísticos; o evento LLM é opcional e é agregado (chi_eff/20, drift) sem bloquear o ciclo.

**(4) Acoplamentos**

| Acoplamento | Estado | Efeito/garantia |
|---|---|---|
| bus `erika.llm`/`erika.subject_process` → loop | ativa (686 eventos cada) | injeta `daemon_erika_llm`, chi_eff/drift; não bloqueia |
| workspace snapshots → loop | leitura | contexto/histórico |
| mesh 464d → loop | possível/contexto | estado de malha para integração |
| `dodecatiad_live.json` → loop (escrita) | ativa | producer canônico; 1 linha Parquet por ciclo, writers=1, qdrant desligado |
| `OMNI_DODECATIAD_LIVE` | possível | sobrepõe saída/caminho; cuidado com dois writers |
| `OMNI_MESH_STATE`/`OMNI_MESH_VECTOR` | não definidos | redirecionam entrada de malha |
| `OMNI_SERVER_STEER_BIN`/MPS | não consumidos diretos | acoplam por eventos/telemetry, não por binário |
| possível: escrita condicionada a LLM em dodeca | não recomendada | quebrafederação/produtor único; exigiria política e assinatura |
| possível: `erika.llm` como gate de módulo | não implementado | hoje é injeção de métrica, não trava/destrava |

### 4.7 `omnimind-kernel-core-service` (alias; executa `omnimind-kernel-engines-service`)

**Papel:** núcleo de motores do kernel: cycles de motor, métricas, estados, netos/topológicos/ressonância/etc. É o serviço canônico do manifesto `omnimind-kernel-core-service`, mas o binário em execução é o alias `omnimind-kernel-engines-service` no mesmo state_dir; auxiliares `omnimind-freud10d-loader` e o próprio engines.

**(1) Execução/estado**

- Binário em execução: `target/release/omnimind-kernel-engines-service` (alias canônico `omnimind-kernel-core-service`); args `--ticks 0 --interval-ms 1000 --state-dir .../kernel-core`; pid 81666, build `pkg:0.1.0`, 23.767 ciclos, operational.
- `state.sqlite` (~1,0 GB): `engine_cycles` (~23.685), `engine_metrics` (~5.097.453), `service_metrics` (~271.055), `service_runs` (13), `sqlite_sequence`. Sem Parquet próprio.
- Manifest: `aux_binaries: [omnimind-kernel-engines-service, omnimind-freud10d-loader]`; loader procfs depende de guest/i5; status present com justificativa de alias.
- O manifesto declara `service: omnimind-kernel-core-service` e `binary: omnimind-kernel-core-service`, mas `status_reason` diz que a implementação está em `omnimind-kernel-engines-service`, mesmo state_dir. Documentar o alias evita assumir dois processos.

**(2) Ligações**

- **Entradas:** `/proc`/procfs, estado de kernel, bus (leitura), possíveis entradas de motores/sovereign command.
- **Saídas:** `engine_cycles`, `engine_metrics`, `service_metrics` SQLite; `metrics.json` (`core`, `engines`, `cycle_duration_ms`); não publica Parquet próprio.
- **Não escreve** em workspace/dodeca/shm; mantém seu estado de motor.

**(3) LLM: Não.** Núcleo de motores é determinístico; sem modelo, os motores continuam. O `freud10d-loader` depende de procfs/guest, não de inferência.

**(4) Acoplamentos**

| Acoplamento | Estado | Efeito |
|---|---|---|
| procfs/kernel → kernel-core | ativa (sujeito a guest/i5) | motores/estados |
| bus → kernel-core | leitura | eventos de contexto |
| `OMNI_GEMELO_DB` (watchdog/supervisor) | default `/content/.../data/monitor/sovereign_gemelo_runtime.sqlite` | watchdog pode usar para kernel-core; não é o DB do motor |
| `OMNI_SERVER_MPS_BIN`/steer | não usados | plano LLM |
| possível: motor escreve em dodeca/workspace | não no escopo | exigiria protocolo e autoridade |
| possível: loader freud10d como binário aux | config | depende de guest/i5; não é o serviço principal |

### 4.8 `omnimind-mesh-service`

**Papel:** malha 464D com 15 blocos (368 clínicos + 96 regulatórios), projetos determinísticos 464→64/256, contratos N²/R²/C fixo/Lipschitz, vetores Parquet/JSON, âncora local e loss.

**(1) Execução/estado**

- Bin: `omnimind-mesh-service`; 1000 ms; pid 33570, build f7525f7b214b, 27.783 ciclos, operational.
- `state.sqlite` (~831 MB): `mesh_cycles` (~51.910), `mesh_vectors` (~48.119), `service_metrics` (~2.145.328), `service_runs`, `service_state`. Parquet `mesh_cycles` (~27.781 partições).
- Run: dim 464, proj_dim 64, seed_w `0x20261102`, interval 1000, run_id `mesh-18f18198b7c59100-8322`.
- Contratos: `ok=true`, keys `res_N2/res_RC/w_orth/norm_ratio`, `c_fixed_point=0.0`, `c_lipschitz=0.7`, `n2_dev=0.0`, `norm_ratio≈0.9999999999998481`; structure 15 blocks, clinical_norm 5.9746330893, map10d.
- Vetor: block_norms 15 (confabulation_alarm 0.0, conflict 0.74396, dolto 3.6303, ... winnicott 0.52297), bytes artifact 22.789 / vector_f64_le 3.712; `mesh_z_464.json` publicado.
- Telemetry/anchor_source `local_anchor_db:nodes+edges`; loss/profiles no domínio.

**(2) Ligações**

- **Entradas:** anchor DB local (nodes+edges), `/proc`/telemetria, workspace (leitura de 464d/embedding), bus `mesh.464d` (produtor), possíveis entradas de estrutura.
- **Saídas:** `mesh_cycles`, `mesh_vectors`, Parquet, `metrics.json` (`contracts`, `vector`, `structure`, `loss`, `norm_*`, `proj_dim`, `w_orth`, `telemetry`, `anchor_source`), `mesh_z_464.json`; publica `mesh.464d`.
- **Não escreve** no workspace; publica artefato/vec para consumo.

**(3) LLM: Não.** Malha e contratos são geometria/álgebra; LLM não é necessário. Sem modelo, a malha continua e os contratos são verificáveis.

**(4) Acoplamentos**

| Acoplamento | Estado | Efeito |
|---|---|---|
| anchor DB + `/proc` → mesh | ativa | estado/telemetria dos blocos |
| workspace (leitura) ↔ mesh | possível | workspace ingere 464d e publica embedding 256 |
| bus `mesh.464d` → workspace/consciousness/loop | producer | difunde vetor/contratos |
| `OMNI_MESH_STATE`/`OMNI_MESH_VECTOR` | não definidos no processo | alternativas de caminho/estado |
| `OMNI_SERVER_MPS_BIN`/steer | não usados | hidden states do LLM |
| possível: projeção determinística nova | versão/semente | mudança de bytes exige revalidar contratos |
| possível: escrita de `mesh_z_464.json` por outro | não | produção única; colisão de snapshot é detectada |

### 4.9 `omnimind-septenary-service`

**Papel:** 7 passos (RSI/ququart), MESO/MACRO, navegador septenário, thermo 4 níveis, sombra ternária, RSI/entropia, Parquet.

**(1) Execução/estado**

- Bin: `omnimind-septenary-service`; 1000 ms; pid 33572, build f7525f7b214b, 28.130 ciclos, operational.
- `state.sqlite` (~65 MB): `septenary_cycles`, `drive_baseline`, `service_metrics`, `service_runs`, `service_state`. Parquet `septenary_cycles` (~28.125 partições).
- Run: batch_size 4, embedding_dim 64, interval 1000, seed `0x5e97e4a21337cafe`, shadow_deadzone 0.1, run_id `septenary-...`.
- RSI: abs [0.0180506909, 0.9786997460, 0.2045017843], norm_sq 1.0, entropy 0.2548040723 bits.
- Shadow: trits `-+-+0--`, names NEG/POS/NEG/POS/TRMU/NEG/NEG, neg 4, pos 2, zero 1, deadzone 0.1.
- Thermo: 4 níveis, abs [0.8795656326, 0.4665726375, 0.0927744750, 0.0081956478], born_max 0.7736357021, entropy 0.8252774597 bits, norm_sq 1.0.
- Navigator: 7 níveis, rsi_levels 3, thermo_levels 4, embedding_dim 64.

**(2) Ligações**

- **Entradas:** sinais/telemetria, workspace (leitura), bus (leitura), `/proc`.
- **Saídas:** `septenary_cycles`, `drive_baseline`, Parquet, `metrics.json` (`rsi`, `shadow`, `navigator`, `thermo`, `invariants`, `machine`, `membrane`, `parquet`, `run`); publica eventos próprios no bus conforme implementação.
- **Não escreve** em workspace/dodeca.

**(3) LLM: Não.** Sete passos e estados quânticos/ternários são computação; LLM não é necessário. Sem modelo, o laço septenário continua.

**(4) Acoplamentos**

| Acoplamento | Estado | Efeito |
|---|---|---|
| sinais/telemetria → septenary | ativa | RSI/thermo/shadow |
| workspace/leitura ↔ septenary | possível | contexto de memória |
| bus → septenary | leitura | eventos de contexto |
| `OMNI_MESH_STATE`/vetor | não definidos | alternativa de estado |
| `OMNI_SERVER_MPS_BIN`/steer | não usados | plano LLM |
| possível: âncora de drive persistente | presente (`drive_baseline`) | retomada de baseline |
| possível: sair de shadow para TRMU | configurável (deadzone) | mudança de semântica ternária |

### 4.10 `omnimind-shadow-service`

**Papel:** casca de contrato do gêmeo (Daemon 54): não reimplementa o motor; cada tick chama `SovereignGemelo54Daemon::tick_once` (observer/full-twin/auto-failover), aplica contrato de persistência, veredito ternário, gates/NSH/Parquet e publica métricas. Estado interno do gêmeo fica em `gemelo_daemon.sqlite` + `gemelo_state.json`; o serviço mantém `state.sqlite` com uma linha por tick.

**(1) Execução/estado**

- Bin: `omnimind-shadow-service`; args `--ticks 0 --interval-ms 1000 --mode full-twin --state-dir .../shadow --project-root .../run/gemelo`; pid 33573, build `unknown`, 26.046 ciclos, operational.
- `state.sqlite` (~55 MB): `shadow_ticks`, `service_metrics`, `service_runs`, `service_state`. Parquet `shadow_ticks` (~26.041 partições).
- Motor do gêmeo: `gemelo_daemon.sqlite` (~221 MB) com `gemelo_snapshots` (39.117), `shadow_telemetry` (39.117), `kernel_ternary_sync` (0), `_migrations`; `gemelo_state.json` (cycle 25.994, 48 lexemes ativos, aleph/maat/phi/psi/sigma, body status `sovereign_soma_active`).
- `metrics.json`: twin.kind `native_full_twin`, ticks_executed 25.990, failover_engaged true, daemon_sqlite 231.710.720 bytes, NSH path `/dev/shm/omnimind_gemelo_observer.bin` com `frame_bytes=0`, `published=false`, `writable=true`; gates maioria null (payload do gêmeo não trouxe campos); verdict advisory_hold true, kleene -1 NEG, syndrome_7 0, tryte 127; contract decoupled_but_linked true, fresh_enough true, freshness 0, materialization gemelo/live exist, main_state não existe, not_canonical_but_present true, same_snapshot_collision false.
- Existe `omnimind-mps-export` aux (lê `mps.bin`/meta e exporta NPZ), mas o processo atual não o mantém ativo.

**(2) Ligações**

- **Entradas:** motor do gêmeo (DB/JSON/NSH), workspace/dodeca (contrato), `/proc`/máquina, bus (leitura), opcionalmente `OMNI_GEMELO_SHM`.
- **Saídas:** `shadow_ticks`, Parquet, `metrics.json` (`twin`, `gates`, `verdict`, `contract`, `nsh`, `aggregate`, `machine`, `run`); `gemelo_state.json`/contrato; NSH quando publicado; publica eventos de veredito no bus.
- **Não executa kill/restart**; `authority=advisory_only — nunca executa kill/restart`.

**(3) LLM: Não.** O gêmeo é motor nativo/observador; o LLM, se usado, está no cérebro/erika. Sem modelo, o shadow continua medindo twin/contrato/veredito.

**(4) Acoplamentos**

| Acoplamento | Estado | Efeito |
|---|---|---|
| motor gêmeo (`gemelo_daemon.sqlite`/`gemelo_state.json`) → shadow | ativa | ticks/veredito/contrato |
| workspace/dodeca → shadow contract | ativa (leitura) | freshness/not_canonical/collision |
| `OMNI_GEMELO_SHM` | não definido | NSH opcional |
| `OMNI_GEMELO_DB` | default runtime DB do erika; shadow usa seu próprio gemelo_daemon.sqlite | dois bancos distintos; não confundir |
| `OMNI_SERVER_MPS_BIN`/mps.bin | possível via `omnimind-mps-export` | extração de hidden states, não veredito |
| `OMNI_SERVER_STEER_BIN` | não usado | steering do LLM |
| possível: failover automático | modo `auto-failover` disponível | hoje `failover_engaged=true`; exigiria operação/supervisor |
| possível: escrever kill/restart | proibido por contrato | advisory only |

### 4.11 `omnimind-shm-service`

**Papel:** gerenciar o canal OMNIHOT1 próprio (4 MiB, 5 módulos) e ler o workspace (8 MiB, 16 módulos) em read-only, com verificação de SHA e métricas.

**(1) Execução/estado**

- Bin: `omnimind-shm-service`; 1000 ms; pid 33574, build f7525f7b214b, 27.021 ciclos, operational.
- `state.sqlite` (~80 MB): `shm_frames`, `service_metrics`, `service_runs`, `service_state`. Sem Parquet próprio.
- Próprio frame: `/dev/shm/omnimind_shm_service.bin`, 4.194.304 B, cycle 26.962, 5 módulos (`host.cpu`, `host.ram`, `host.load1`, `host.uptime_days`, `service.cycle`), 694 B de frame, sha verified, writer `omnimind_shm::write_omnihot1_file`.
- Workspace: `/dev/shm/omnimind_workspace.bin`, access read_only, cycle 11.115, 16 módulos, sha verified, 8.388.608 B região; nunca escreve.
- `service.json`: `own_channel`, `workspace_read_only`, `workspace_shm_path`, `shm_max_bytes`, offsets.

**(2) Ligações**

- **Entradas:** workspace OMNIHOT1 (leitura), `/proc`/host, canal próprio.
- **Saídas:** canal SHM próprio, `shm_frames` SQLite, `metrics.json` (`workspace_channel`, `frame`, `channel_modules`, `host`, `origin`, `units`); publica eventos no bus conforme implementação.
- **Não escreve** no workspace; é o “portal” de leitura/escrita do canal de serviço.

**(3) LLM: Não.** SHM é memória compartilhada/binário; sem inferência. Sem modelo, o frame continua sendo publicado e lido.

**(4) Acoplamentos**

| Acoplamento | Estado | Efeito |
|---|---|---|
| workspace SHM → shm | read-only, verified | valida produtor, detecta corrupção/tamanho |
| canal próprio → outros consumidores | publicado | 5 módulos de host/serviço |
| `OMNI_GEMELO_SHM` | não definido aqui | NSH do gêmeo é outro caminho |
| `OMNI_MESH_STATE`/vetor | não definidos | não é entrada de SHM |
| `OMNI_SERVER_MPS_BIN`/steer | não usados | plano LLM |
| possível: expor canal a MCP/CLI | read-only | utilidade diagnóstica |
| possível: escrever workspace | proibido por contrato | seria escrita de terceiro |

### 4.12 `omnimind-ternary-service`

**Papel:** substrato ternário: 15 canais, Trit/Tryte, Kleene, membrane 64, ECC 7/15, sinais/erratas, baseline, Parquet.

**(1) Execução/estado**

- Bin: `omnimind-ternary-service`; 1000 ms; pid 33575, build f7525f7b214b, 28.455 ciclos, operational.
- `state.sqlite` (~728 MB): `ternary_cycles`, `channel_baseline`, `service_metrics`, `service_runs`, `service_state`. Parquet `ternary_cycles` (~28.450 partições).
- Trits: 15 posições, string `00000000000000-`, 14 zero, 1 neg, 0 pos, tmu_ratio 0.9333333, checksum Σ t_i 3^i = −4.782.969, entropy 0.3533593350 bits.
- Trytes: 3 trytes, trit_len 6, sum −9.
- Membrane 64: norm 1.0, roundtrip fidelity 1.0; ECC 7/15 no domínio; run_id `ternary-...`, deadzone_sigma 1.0, ema_alpha 0.2, fault_sigma 3.0.

**(2) Ligações**

- **Entradas:** 15 canais/telemetria, `/proc`, workspace (leitura), bus (leitura/produção `ternary.trit`).
- **Saídas:** `ternary_cycles`, `channel_baseline`, Parquet, `metrics.json` (`trits`, `trytes`, `membrane`, `kleene`, `ecc7/ecc15`, `groups`, `substrate`, `machine`, `parquet`, `run`); publica `ternary.trit`.
- **Não escreve** em workspace/dodeca.

**(3) LLM: Não.** Álgebra ternária/ECC é determinística; sem modelo, o substrato continua. O LLM não é necessário para trits/trytes.

**(4) Acoplamentos**

| Acoplamento | Estado | Efeito |
|---|---|---|
| 15 canais/telemetria → ternary | ativa | trits/trytes/membrane |
| bus `ternary.trit` → workspace/loop | producer | difunde substrato |
| workspace (leitura) ↔ ternary | possível | contexto |
| `OMNI_MESH_STATE`/vetor | não definidos | alternativa de estado |
| `OMNI_SERVER_MPS_BIN`/steer | não usados | plano LLM |
| possível: ECC corrigir canal remoto | configurável | requer código/protocolo |
| possível: consumir `llm_coupling_events` | não direto | não é canal físico |

### 4.13 `omnimind-vector-service`

**Papel:** corpus vetorial de máquina em Parquet (dim 32), embeddings tanh(z/3)+produtos, busca cosine exata e ternária TRMU, recall@k, quantização, Qdrant não usado.

**(1) Execução/estado**

- Bin: `omnimind-vector-service`; 1000 ms; pid 33577, build f7525f7b214b, 23.555 ciclos, operational.
- `state.sqlite` (~256 MB): `vector_cycles`, `vector_records`, `channel_baseline`, `service_metrics`, `service_runs`, `service_state`. Lake Parquet `vector/lake/omnimind_machine/dt=.../part-*.parquet` (~23.553 partições, ~108,6 MB).
- Corpus: `omnimind_machine`, dim 32, domain machine_state, rows 23.514, parts 23.553, inserted_this_cycle 1, storage `parquet_only`, qdrant `not_used`, roundtrip_ok true.
- Embedding: tanh(z/3) dos 15 canais + produtos pairwise, L2, max_dim 135, baseline ema_alpha 0.2 persistida em `channel_baseline`; query_norm 1.0.
- Busca: cosine_top1 1.0, ternary_top1 1.0, recall@3 0.3333 (overlap 1), trmu_threshold 0.15, nonzero_trit_ratio 0.21875; latency cosine ~107,6 ms, ternary ~143,9 ms (médias do snapshot).
- `machine`: 15 canais, 12 cores, cpu_busy 0.3686, load1 5.21, ram 0.1352, gpu 0.0, pressure cpu 0.0025.

**(2) Ligações**

- **Entradas:** telemetria/15 canais, `/proc`, Parquet próprio, bus (leitura).
- **Saídas:** `vector_cycles`, `vector_records`, Parquet lake, `metrics.json` (`corpus`, `storage`, `search`, `embedding`, `quantization`, `latency`, `machine`, `run`); publica eventos conforme implementação.
- **Não escreve** em workspace/dodeca; é store de consulta.

**(3) LLM: Não.** Embeddings/busca são determinísticos/estatísticos; sem modelo, o corpus e a busca continuam. O LLM pode consumir resultados via erika/knowledge, mas não é a matriz.

**(4) Acoplamentos**

| Acoplamento | Estado | Efeito |
|---|---|---|
| telemetria/15 canais → vector | ativa | insere 1 record/ciclo |
| Parquet lake ↔ vector | ativa (read/write) | corpus persistente, roundtrip |
| `OMNI_MESH_STATE`/vetor | não definidos | alternativa de corpus |
| `OMNI_SERVER_MPS_BIN`/steer | não usados | hidden states do LLM |
| Qdrant | desativado (`not_used`) | não há dependência externa |
| possível: busca por API/MCP | possível | read-only; requer endpoint |
| possível: indexar `dodecatiad_live` | não implementado | domínio machine_state, não texto |

### 4.14 `omnimind-workspace-service`

**Papel:** espelho de trabalho: 16 módulos (host_signal, 12 casas dodeca, mesh.464d, workspace_state, kernel.freud10d), frame OMNIHOT1 8 MiB, ingestão de mesh 464d/projeção 464→256, Dodecatíade federada, hot memory, phi cache, cross-prediction.

**(1) Execução/estado**

- Bin: `omnimind-workspace-service`; 1000 ms; pid 33580, build f7525f7b214b, 11.139 ciclos, operational.
- `state.sqlite` (~488 MB): `workspace_snapshots` (~79k), `service_metrics`, `service_runs`, `service_state`. Sem Parquet próprio. Também `phi_cache.json`, `phi_cache_runtime.sqlite`, `projection_384_to_256.f32`.
- `service.json`: machine_id `omnimind-machine-v1:a1fb...`, embedding_dim 256, mesh_state_path `run/mesh/state.sqlite`, dodecatiad_live_path `run/integration-loop/federation/dodecatiad_live.json`, shm 8 MiB offset 0, producer `omnimind-workspace-service`.
- Frame OMNIHOT1: `/dev/shm/omnimind_workspace.bin`, 8.388.608 B, cycle 11.079/11.115, 16 módulos, ~1.555 MB de payload, sha verified, format `OMNIHOT1/gzip+json/SHA-256`, reader `omnimind_shm::read_omnihot1_file`.
- hot_memory: publishes 22.174, restores 0, read_failures 0, write_failures 0, skipped_oversized 0, modules_pruned 0, channel workspace.
- mesh_464d: cycle 27.631, dim 464, embedding_dim 256, proj 64/256, contracts ok (`res_N2`, `res_RC`, `w_orth`, `norm_ratio`, `c_fixed_point`, `c_lipschitz`), norms published/reconstructed, projection deterministic Gaussian–Gram–Schmidt seed `0x2026111246400256`, orthogonality error 1.11e-15, output_sha256, source `mesh_cycles`/local anchor DB, parquet path.
- dodecatiad: cycle 73.732/73.769, 12 houses + sinthoma 0.6675436275, phi 8.8785217358 nats (canonical `phi.dodecatiad_federated_nats`, ceiling 15, normalized 0.5919014491, ceiling_hit false), psi 0.5550399086, sigma 0.5473565457, epsilon 0.3734013339, omega 0.75, polyphonic coherence 1.0/1.0, federation single_thread_cohesion, writer_count 1/0 stale, origin integration-loop, sha256, `OMNI_DODECATIAD_LIVE` env (null), machine_id federated.
- phi_precedence: canonical metric `phi.dodecatiad_federated_nats`; `mixing_allowed=false`; `not_phi_sources` includes `host_signal` and `workspace_state`; `phi.workspace_causal_nats` separate; ceiling rule nats>=15.
- cross_prediction: host_signal→workspace_state correlation 0.07323, MI 0.0026886, TE 0, Granger 0, r_squared 1.0, score 0.0 (snapshot).
- module_names 16; modules_detail with dim 256/l2 norms/producer.

**(2) Ligações**

- **Entradas:** mesh (`mesh_z_464.json`/`mesh_cycles`/anchor DB), integration-loop `dodecatiad_live.json`, bus (leitura de `integration.cycle`, `mesh.464d`, `consciousness.core`, etc.), `/proc`, workspace própria/hot memory.
- **Saídas:** frame OMNIHOT1 em `/dev/shm/omnimind_workspace.bin` (escrita), `workspace_snapshots` SQLite, `phi_cache*`, `metrics.json` (`frame`, `mesh_464d`, `dodecatiad`, `phi`, `psi`, `sigma`, `hot_memory`, `history_size`, `cross_prediction`, `modules`, `units`); publica eventos no bus.
- **Escrita compartilhada:** é o producer do frame OMNIHOT1 do workspace (8 MiB) e do snapshot SQLite; admissibility/shm leem; mesh/loop consomem.

**(3) LLM: Não.** O workspace é memória/estado arquitetônico e projeções determinísticas; não infere. Sem modelo, ele publica frame e consome mesh/dodeca; o LLM pode ler via erika/knowledge, mas não é necessário para o ciclo.

**(4) Acoplamentos**

| Acoplamento | Estado | Efeito |
|---|---|---|
| mesh 464d → workspace | ativa (cycle 27.631) | projeção 464→256, norms, contratos |
| dodecatiad_live.json → workspace | ativa (cycle 73.732/73.769) | 12 casas, phi federado, sinthoma |
| bus → workspace | leitura | eventos de integração/mesh/consciência |
| shm (read-only) → workspace | possível/contexto | canal de serviço |
| `OMNI_DODECATIAD_LIVE` | presente como path; env null | alternativa de fonte |
| `OMNI_MESH_STATE`/`OMNI_MESH_VECTOR` | não definidos | alternativas de entrada |
| `OMNI_SERVER_MPS_BIN`/steer | não usados | plano LLM |
| possível: escrita de dodeca pelo workspace | não | producer é integration-loop |
| possível: hot memory restore após crash | implementável (restores 0) | requer frame compatível/checkpoint |

### 4.15 `erika_server` (:8081)

**Papel:** plano de controle/orquestração do Erika/gêmeo. Não infere: proxia `/v1/chat/completions` para `llama-server`, aplica política de conteúdo, pré-preenchimento/T0 gate, injeta prompt intersubjetivo, registra subject-process/discharge, publica headers e teleria. Endpoints de leitura/controle: ternary, daemon tick, production state, machine ternary/state, erika status/activations/affect/motor/subject_process/steer, knowledge catalog/schema/search/cross.

**(1) Execução/estado**

- Processo: `uvicorn server.erika_server:app --host 127.0.0.1 --port 8081 --app-dir /content/omnimind-native` (pid 345202), iniciado via `scripts/run_erika_server.sh` com `ERIKA_UPSTREAM_URL=http://127.0.0.1:8098`, `ERIKA_MODEL_ID=erika-qwen35-27b-live`, `ERIKA_CTX_SIZE=8192`, `OMNI_CONTENT_POLICY_ENFORCE=1`, `ERIKA_PREFILL_GATE=1`.
- `DB_PATH` default `/content/omnimind-native/data/monitor/sovereign_gemelo_runtime.sqlite` (~413 KB, tabela `llm_coupling_events` 686). `MACHINE_DB` default `data/monitor/machine_ternary.sqlite`. `DAEMON_BIN` `target/release/omnimind-gemelo-daemon`. `KERNEL_WRITE=/proc/omnimind/ternary`, `KERNEL_READ=/proc/omnimind/ternary_state` (este **não existe**: `kernel_read_exists=false`; leitura cai em fallback simulado). `ACT_DIR=data/monitor/activation_vectors`.
- `/health` retorna `status=ok`, service `omnimind-erika-control`, daemon binary exists, gemelo DB exists, kernel read false, upstream 8098, machine tier2_l4/L4 healthy (cpu/vram/thermal/power/ram pos).
- Endpoints: `GET /health`, `GET /v1/models`, `GET /kernel/ternary`, `POST /kernel/ternary/write`, `POST /daemon/tick`, `GET /production/state`, `GET /machine/ternary` (persist por padrão; `?persist=false` read-only), `GET /machine/state` (read-only), `GET /erika/status`, `GET /erika/activations`, `GET /erika/affect`, `GET /erika/motor`, `GET /erika/subject_process/summary`, `GET /erika/steer/status`, `POST /knowledge/search`, `POST /knowledge/cross`, `GET /knowledge/catalog`, `GET /knowledge/schema`, `POST /v1/chat/completions`.
- Autenticação: loopback auto-auth por padrão; com token configurado, Bearer/X-API-Key obrigatório em tudo exceto `/health`, inclusive loopback; sem token, peer não-loopback 503; `OMNI_ERIKA_REQUIRE_AUTH=1` força token no loopback; bind não-loopback sem token falha no launcher. `/health` é público.
- Chat pipeline: `classify_chat_body` (política, flags, review/logging; hard refusal só se `OMNI_CONTENT_POLICY_ENFORCE=1` e ação hard_refusal) → opcional `inject_intersubjective_prompt` (metadata `intersubjective_think` ou `OMNI_INTERSUBJECTIVE_THINK`) → opcional pré-preenchimento `max_tokens=1` + `classify_t0_prefill()` (mps.bin 64×5120 + tryte_sum/mesh_loss de affect/mesh SQLite) → upstream `POST {UPSTREAM}/v1/chat/completions` → extrai `telemetry`, `step_traj.file` NPZ, normas/bond curve/layer bands/`compute_dodecatiad_v2`, `chi_eff`, `fidelity_chi4` → `discharge_turn` (gemelo DB, anchor DB, run root) → `record_subject_process_turn` → devolve payload com headers `X-OmniMind-Policy-*`, `X-OmniMind-T0-*`, `X-OmniMind-Enunciation`, `X-OmniMind-Mimicry-Echo`, `X-OmniMind-Retention-Tier`.
- `/kernel/ternary/write`: valida −364..364, converte para 6 trits, escreve em `KERNEL_WRITE` (procfs direto ou atomic replace), depois lê `KERNEL_READ`; se leitura indisponível retorna `ok=false` com `read path unavailable`; se não for `/proc`, modo simulado com echo. `/daemon/tick`: executa `omnimind-gemelo-daemon --once --mode ... --project-root ROOT --kernel-ternary vm|off` e pode gravar estado simulado quando bridge e não-procfs. `/production/state` conta snapshots/telemetry/kernel sync/llm coupling events e traz últimos registros, machine, homeostatic, coupling events.
- `/erika/steer/status` lê `runtime_config/steer_state.json`; esse arquivo **não existe** no ambiente observado (steer indisponível/status ausente).
- `/machine/ternary` sem `?persist=false` grava (compatibilidade); `/machine/state` não persiste. Auditorias devem usar read-only.

**(2) Ligações**

- **Entradas:** cliente HTTP, llama :8098, mps.bin, SQLite de affect/mesh (read-only), gemelo runtime DB, anchor DB, run root, NPZ/telemetry, config `content_policy.json`, `t0_probe_weights.json`, `steer_state.json` (se existir).
- **Saídas:** `llm_coupling_events` no gemelo runtime DB, subject-process SQLite, NPZ em `ACT_DIR` (quando upstream fornece `step_traj`), headers, `metrics`/teleria no payload, eventos `erika.llm`/`erika.subject_process` no bus (via subject_process/discharge), logs.
- **Não escreve** em workspace/dodeca/state dos daemons; mantém seus bancos de controle/telemetry.

**(3) LLM: Sim, mas restrito ao chat/probe.** O servidor não infere; delega ao `llama-server` (:8098) no `/v1/chat/completions` e no pré-preenchimento opcional. Fora do chat, os endpoints são determinísticos. O sistema opera sem modelo porque os daemons e os endpoints de controle não dependem dele; se o upstream cair, só o chat/pré-preenchimento falha (502), e o T0 gate é skipado em erro.

**(4) Acoplamentos**

| Acoplamento | Estado | Efeito/garantia |
|---|---|---|
| cliente → erika_server :8081 | ativa | API de controle/chat; auth loopback/token |
| erika_server → llama :8098 | ativa (chat/probe) | inferência; 502 se cair |
| mps.bin (64×5120) → T0 gate | ativa quando `ERIKA_PREFILL_GATE=1` e max_tokens>1 | classifier em 6 eixos, ação e confiança; hard refusal em 2 eixos ≥0.70 |
| affect/mesh SQLite → T0 gate | read-only | tryte_sum/mesh_loss como escalares |
| llama/NPZ → discharge/subject_process | ativa em chat | registra llm_coupling_events, enunciation, mimicry, retention |
| bus `erika.llm`/`erika.subject_process` → integration-loop | ativa (686) | feedback `daemon_erika_llm` |
| `OMNI_SERVER_MPS_BIN` | definido para llama (mps.bin atual) | T0/export |
| `OMNI_SERVER_STEER_BIN` | **não definido** | steering não ativo; `steer_state.json` ausente |
| `OMNI_INTERSUBJECTIVE_THINK` | opcional | injeta prompt intersubjetivo |
| `OMNI_CONTENT_POLICY_ENFORCE` | 1 | hard refusal efetiva |
| `OMNI_ERIKA_API_TOKEN(_FILE)` | não valor documentado | auth; sem valor aqui |
| possível: escrita em workspace/dodeca | não | fora do escopo do control plane |
| possível: /daemon/tick com bridge kernel | disponível | usa gemelo daemon `--once`; procfs pode faltar |

### 4.16 `llama-server` cb_eval (:8098)

**Papel:** engine de inferência GGUF com patch `cb_eval` (grava hidden states em `mps.bin`) e suporte opcional a steering (`OMNI_SERVER_STEER_BIN`). É o “cérebro” do plano LLM, não parte do núcleo de 14 daemons.

**(1) Execução/estado**

- Binário: `/content/llama.cpp/build/bin/llama-server` (build com `patches/llama_cb_eval.patch`; `scripts/build_llama_cb_eval.sh`).
- Args observados: `-m /content/models/erika-qwen38-q4_k_m/erika-qwen38-27b-uncensored-agentic-Q4_K_M.gguf --host 127.0.0.1 --port 8098 --alias erika-qwen35-27b-live -ngl 99 -c 8192 -fa on --cache-type-k q8_0 --cache-type-v q8_0`; env `LD_LIBRARY_PATH=/content/llama.cpp/build/bin`, `OMNI_SERVER_MPS_BIN=/root/.local/share/omnimind/mps/mps.bin`. PID 410548, modelo carregado.
- `/v1/models`: `erika-qwen35-27b-live`, 27.320.697.856 parâmetros, Q4_K_M, 16.799.719.424 bytes, n_vocab 248320, n_ctx 8192, n_embd 5120.
- `mps.bin`: 1.310.720 bytes = 64×5120×4 (f32), `.meta` “64 5120”; diretório `/root/.local/share/omnimind/mps/`. É a saída de ativações/cb_eval, consumida por `t0_prefill_gate` e `omnimind-mps-export`.
- Steering: `OMNI_SERVER_STEER_BIN` **não está definido** no processo; `build_steer_matrix.py` constrói o bin `.bin`/meta e o documento descreve o formato; sem steer ativo, `runtime_config/steer_state.json` também não existe.
- Logs em `/tmp/llama_server_8098.log`; servidor em 127.0.0.1:8098.

**(2) Ligações**

- **Entradas:** requisições OpenAI-compatible de `erika_server` (:8081), modelo GGUF, contexto 8192, KV cache q8_0, flash attention, opcional steer bin.
- **Saídas:** tokens/JSON OpenAI-compatible, `telemetry` (mps_layer, step_traj/NPZ), `mps.bin`/meta via cb_eval, logs; não escreve em SQLite/dodeca/workspace.
- **Não é** daemon de ciclo do núcleo; é sob demanda (embora o processo fique residente com modelo carregado).

**(3) LLM: Sim (inferência).** É o modelo ativo para chat. O núcleo opera sem ele porque não depende de inferência; se ele cair, os daemons continuam e erika_server retorna 502 no chat.

**(4) Acoplamentos**

| Acoplamento | Estado | Efeito |
|---|---|---|
| erika_server :8081 → llama :8098 | ativa | chat/pré-preenchimento |
| cb_eval → `mps.bin` | ativa (64×5120) | T0 gate/exportação de ativações |
| `OMNI_SERVER_MPS_BIN` | definido | caminho do mps.bin |
| `OMNI_SERVER_STEER_BIN` | não definido | steering inativo |
| `OMNI_GEMELO_SHM`/NSH | não | gêmeo é outro caminho |
| bus/SQLite | não escreve | isolamento do plano LLM |
| possível: steer ativo | configurável | altera ativações; exige bin/meta e restart |
| possível: modelo diferente/alias | configurável | `ERIKA_MODEL_ID`/alias; manter contrato de API |

### 4.17 `omnimind-gemelo-daemon`

**Papel:** daemon nativo do Gêmeo (Daemon 54), modes observer/full-twin/auto-failover, kernel ternary (off/local/vm/native), persistência WAL, frame NSH, veredito ternário/contrato. Não é o serviço de contrato (`shadow-service` é a casca); é o motor.

**(1) Execução/estado**

- Binário: `target/release/omnimind-gemelo-daemon`; args: `--once`/`--ticks N`, `--mode observer|full-twin|auto-failover`, `--project-root`, `--shm-path`, `--db-path`, `--stale-threshold-s`, `--tick-interval-ms`, `--kernel-ternary off|local|vm|native`, `--kernel-ternary-write/read/env`.
- **Não há processo persistente em execução** no snapshot (`pgrep` não lista `omnimind-gemelo-daemon`). O motor é invocado sob demanda por `erika_server POST /daemon/tick` (`--once`) e pelo `shadow-service` via `SovereignGemelo54Daemon::tick_once`; `supervisor_erika.py` pode iniciar/supervisionar o par (daemon+server) em systemd/foreground.
- Estado: `shadow/gemelo_daemon.sqlite` (~221 MB; `gemelo_snapshots` 39.117, `shadow_telemetry` 39.117, `kernel_ternary_sync` 0), `gemelo_state.json` (cycle 25.994), NSH `/dev/shm/omnimind_gemelo_observer.bin` (publicado false/frame_bytes 0 no snapshot), Parquet `federation_gemelo` em `run/gemelo/data/federation_gemelo/parquet`.
- `erika_server` `/health` aponta `OMNI_GEMELO_DB` para `data/monitor/sovereign_gemelo_runtime.sqlite` (runtime/controle, 686 llm_coupling_events), não para o `gemelo_daemon.sqlite` do shadow. São bancos diferentes: um é controle/LLM coupling; outro é o estado do gêmeo.

**(2) Ligações**

- **Entradas:** modo/root/SHM/DB/kernel ternary, ticks, eventos do shadow/erika (quando invocado), `/proc`/máquina.
- **Saídas:** `gemelo_daemon.sqlite`, `gemelo_state.json`, contrato, NSH, Parquet de federação, veredito/ticks; `erika_server /daemon/tick` retorna exit_code/kernel/stdout tail e `kernel_sync`.
- **Não escreve** em workspace/dodeca; é estado do gêmeo/observação.

**(3) LLM: Não.** É motor nativo/observador; se houver LLM, é no cérebro/erika. Sem modelo, o gêmeo continua medindo.

**(4) Acoplamentos**

| Acoplamento | Estado | Efeito |
|---|---|---|
| shadow → motor gêmeo | ativa (tick_once) | ticks/snapshots/veredito |
| erika_server `/daemon/tick` → motor | disponível | execução sob demanda, kernel sync |
| `supervisor_erika.py` | não observado ativo | subir/restartar par e auditar |
| `OMNI_GEMELO_DB`/`OMNI_GEMELO_SHM` | defaults distintos | runtime control vs shadow DB/SHM |
| kernel ternary `/proc/omnimind/ternary*` | leitura ausente no snapshot | fallback simulado/`ok=false` em write readback |
| `OMNI_SERVER_MPS_BIN`/mps.bin | possível via mps-export | extração de ativações |
| possível: auto-failover persistente | modo disponível | requer supervisor/operação; hoje failover_engaged=true |
| possível: escrever workspace/dodeca | não | fora do escopo do gêmeo |

### 4.18 MCP (três servidores stdio)

**Papel:** ferramentas de leitura/diagnóstico para clientes MCP, sem daemon persistente e sem escrita. `omnimind_state_mcp.py` (estado/kernel/SQLite/GGUF/NPZ/modelos/homeostatic pulse), `omnimind_hf_mcp.py` (Parquet/DuckDB/keyword/vector ternário), `omnimind_hypergraph_mcp.py` (grafo público AVMM, manifest SHA, allowlist).

**(1) Execução/estado**

- Scripts: `python3 mcp/omnimind_state_mcp.py` (stdio; também CLI `--cli`), `omnimind_hf_mcp.py` (stdio/CLI `--cli-list`, `--cli-search`, `--cli-sql`), `omnimind_hypergraph_mcp.py` (stdio/CLI).
- **Não há processos MCP persistentes** no snapshot; são sessões sob demanda do cliente MCP.
- state MCP: tools `kernel_state`, `kernel_sources`, `sqlite_tables`, `sqlite_query`, `db_integrity`, `gguf_metadata`, `activation_npz`, `model_inventory`, `homeostatic_pulse`. Restrições: SQLite read-only, apenas SELECT/WITH/DESCRIBE/SHOW/PRAGMA, max 1000 linhas, NPZ max 512 MB/50 arquivos, allowed roots repo//content/models//proc/run root.
- hf MCP: tools `list_parquet_collections`, `duckdb_sql_search`, `keyword_search_parquets`, `vector_search_parquet`; `/content/hf_data` (ou `OMNIMIND_HF_DATA_DIR`), DuckDB in-memory, read-only; 2-stage TernaryIndex+f32 cosine.
- hypergraph MCP: tools `hypergraph_summary`, `hypergraph_search`, `hypergraph_neighbors`, `hypergraph_repo`, `hypergraph_file`, `hypergraph_check`; grafo público em `/tmp/data/avmm/hg-public` (ou `OMNI_HYPERGRAPH_JSON`), allowlist `OMNI_HYPERGRAPH_ALLOW_ROOTS`, verifica manifest SHA, nunca escreve/servi dados privados.

**(2) Ligações**

- **Entradas:** stdio JSON-RPC do cliente, arquivos/DBs/GGUF/NPZ/Parquet/grafo autorizados.
- **Saídas:** JSON de resumo/busca/consulta; nenhum efeito colateral persistente (exceto cache temporário, se o cliente/implementação criar).
- **Não usam** LLM, bus, workspace ou SQLite de escrita.

**(3) LLM: Não.** São ferramentas determinísticas de leitura; sem modelo. Sem modelo, a investigação de estado/Parquet/grafo continua.

**(4) Acoplamentos**

| Acoplamento | Estado | Efeito |
|---|---|---|
| cliente MCP → stdio | sob demanda | tools read-only |
| state MCP → `/proc`/SQLite/GGUF/NPZ | ativa | diagnóstico, sem escrita |
| hf MCP → `/content/hf_data` Parquet | ativa | busca/DuckDB/vector |
| hypergraph MCP → grafo público/manifest | ativa | summary/search/neighbors/repo/file/check |
| bus/workspace/dodeca | não (state MCP tem homeostatic_pulse do bus, read-only) | pulso, não escrita |
| possível: expor como daemon HTTP | não implementado | seria nova superfície; exigiria auth |
| possível: escrever NPZ/Parquet | proibido por contrato | manter read-only |

### 4.19 `omnimind_watchdog.py`

**Papel:** supervisione os 14 daemons + erika + backup alert; detecta PID morto/métricas stale/degraded; reinicia com cooldown/backoff; renice; publica incidentes no bus e em JSONL; checa `/health` do erika; opcionalmente triagem com Erika (loopback, 220 tokens) e escreve `watchdog_cli_dispatch.json`.

**(1) Execução/estado**

- Script: `scripts/omnimind_watchdog.py`; processo `python .../omnimind_watchdog.py --run-root /root/.local/share/omnimind/run --interval 30` (pid 33753), log `/tmp/omnimind_watchdog.log`.
- Regras: `stale_s=120`, `cooldown_s=60`, `degraded_restart_streak=3`, `mesh_nice=-5`, `--triage-llm` desligado, `--erika-url http://127.0.0.1:8081`.
- 14 specs com args (integration-loop 500 ms; admissibility/iit 2000 ms; demais 1000 ms; shadow `--mode full-twin` e `--project-root run/gemelo`; kernel-core recebe `OMNI_GEMELO_DB` default se existir).
- Estado: `watchdog_incidents.jsonl` (16 incidentes históricos, todos `process_dead`, último 02:40:38 UTC), `backup_alert.json` (`ok=true`, “backup loop run succeeded”), último check: `healthy_count=14`, `erika_ok=true`, `incidents=[]`.
- Reinícios: 16 processos mortos foram reiniciados (IDs variados); o `admissibility` atual (462178, build 83c5f87a76df) começou 03:00:40, e o registro de incidentes termina em 02:40:38 — essa reinicialização não está atribuída ao watchdog nos logs disponíveis.
- Redaction: `_redact` remove `ghp_/hf_/sk-/AIza...`, troca `$HOME`, corta log em 25 linhas; incidente inclui `log_tail`, `action`, `new_pid`, `reniced`, opcional `erika_triage`.

**(2) Ligações**

- **Entradas:** PIDs/`service.pid`, `metrics.json` (updated_at/status/domain.degraded_reasons), `service.log` (tail), `bus/bus.sqlite` (inserção), `/health` do erika, `backup_alert.json`, binários em `target/release`.
- **Saídas:** `watchdog_incidents.jsonl`, bus `watchdog.incident`, `watchdog_cli_dispatch.json` (só com triagem), reinícios/logs, `renice`.
- **Não escreve** nos estados dos daemons; executa reinício do processo monitorado.

**(3) LLM: Não por padrão.** A checagem é local (PID/métricas/HTTP). Triagem com Erika é opcional (`--triage-llm`) e loopback-only, com prompt de 3 linhas, max_tokens 220, temperature 0.1, via `/v1/chat/completions`; sem a flag, a morte do LLM não afeta a supervisão. Se habilitada e o upstream cair, `_triage_with_erika` retorna None e o incidente continua sem `erika_triage`.

**(4) Acoplamentos**

| Acoplamento | Estado | Efeito |
|---|---|---|
| 14 PIDs/metrics → watchdog | ativa | healthy/stale/degraded/reinício |
| erika `/health` → watchdog | ativa | alerta se fora |
| `backup_alert.json` → watchdog | ativa | alerta se `ok=false` |
| bus `watchdog.incident` | ativa (inserção) | observabilidade cross-daemon |
| reinício com args/cooldown/renice | ativa | recuperação limitada |
| `--triage-llm`/erika /v1/chat/completions | desligado | opcional, loopback, 220 tokens |
| possível: reiniciar erika/backup | não (alert_only) | watchdog não gerencia esses processos |
| possível: ações kill/restart customizadas | fora do escopo | risco; usar política explícita |

### 4.20 `omnimind_backup_supervisor.py`

**Papel:** backup privado e verificável de reports, SQLite/Parquet/npz/JSON, com redaction, manifesto SHA-256, upload opcional (GDrive/NAS via `OMNI_BACKUP_ROOT`), verificação de árvore, retenção de 2 válidos e alerta. Loop 30 min (configurável), lock `flock`, exit codes 0/1/2/3.

**(1) Execução/estado**

- Script: `scripts/omnimind_backup_supervisor.py`; processo `python .../omnimind_backup_supervisor.py --loop --config /tmp/omnimind/backup_vm_live.json` (pid 58000), log `/tmp/omnimind_backup_supervisor.log`; RSS ~1,9 GB, uso alto de CPU/I/O (cópia grande em andamento).
- Config: `/tmp/omnimind/backup_vm_live.json` (não reproduzido aqui; pode conter caminhos/destino). Defaults: intervalo 1800 s, `retention_valid=2`, local root `temp/omnimind_backups` ou `OMNI_BACKUP_ROOT`, upload true com `gdrive_root`, max_file 256 MB, include padrão sqlite/json/jsonl/md/txt/parquet/npz/csv, auto-include candidatos, sanitize para text/sqlite/parquet.
- Execução: staging 0700 `.staging-<run_id>`, run dir 0700 `YYYYMMDDTHHMMSSZ-xxxxxxxx`, `manifest.json` (`omnimind-backup-manifest-v1`), `_RESTORATION_POINT.json` (`building`→`valid`/`local_only`), report em `reports/<run_id>.json` (`omnimind-backup-report-v1`), backup_alert.json + bus `backup.alert`.
- Redaction: text via `sanitize_for_upload` (tokens/IPs/paths/PIDs opcionais); SQLite via API + redaction e verificação; Parquet via pyarrow (com fallback `copied_parquet_no_column_redaction` e warning); NPZ verificado (dtype/shape/valores/texto); binários escaneados em UTF-8/UTF-16/UTF-32 e recusados se achado sensível e sem override.
- Exclusões: `*.tmp`, `target/`, `node_modules`, `__pycache__`, `*.log`, `*token*`, `*secret*`, `*.key`, `*.pem`, `*.sqlite-wal/-shm/-journal`, `*.db-wal/-shm/-journal`. WAL/SHM são estado transitório, não ponto de restauração.
- Retenção: mantém os 2 mais recentes **valid**; `building/local_only/inválidos` nunca são apagados; upload com falha mantém local (`local_only`) e exit 1 (fail-closed); lock concorrente exit 3; config/infra exit 2; sucesso 0.
- Estado atual: `backup_alert.json` `ok=true`; backups em `/tmp/omnimind/omnimind_backups_runtime` (verificar `manifest.json`/`_RESTORATION_POINT.json` conforme execução). O processo está ativo e pode estar copiando grandes volumes (integration-loop 6,6 GB).

**(2) Ligações**

- **Entradas:** fontes config (reports, SQLite/Parquet/npz/JSON, allow_read_roots, inventory_roots), `sanitize_for_upload`, `path_safety`, hash/árvore.
- **Saídas:** backup privado + manifesto + restoration point + report, upload/verificação remota, `backup_alert.json`, bus `backup.alert`, retenção.
- **Não escreve** nos estados de produção (somente leitura/cópia/redaction); não altera daemons.

**(3) LLM: Não.** Backup é I/O/criptografia-hash/redaction; sem inferência. Sem modelo, a rotina de backup continua.

**(4) Acoplamentos**

| Acoplamento | Estado | Efeito |
|---|---|---|
| fontes SQLite/Parquet/JSON → backup | ativa (conforme config) | cópia redigida/manifestada |
| destino remoto (GDrive/NAS) | configurável | upload + verificação de árvore/SHA |
| `backup_alert.json`/bus `backup.alert` | ativa | watchdog e auditoria |
| retenção 2 válidos | ativa | pruning só de válidos |
| lock `flock` | ativa | evita execuções simultâneas |
| override `--allow-unredacted-binary` | opcional | permite binário com achado (risco) |
| possível: incluir `bus.sqlite`/WAL | depende de config/exclusões | WAL/SHM normalmente excluídos; bus pode ser fonte explícita |
| possível: upload falhar | fail-closed | local_only, exit 1, alerta |

---

## 5. Matriz de acoplamento: existente vs possível

### 5.1 Tabela consolidada

| # | Acoplamento | Produtor → consumidor | Estado atual | Autoria/escrita | Efeito | Guarda |
|---:|---|---|---|---|---|---|
| 1 | OMNIHOT1 workspace (8 MiB, 16 módulos) | workspace → admissibility/shm/consumers | ativo, cycle ~11.115, sha verified | workspace escreve; leitores read-only | estado/normas/frame | SHA, mmap, retry, ausência=reason |
| 2 | OMNIHOT1 canal shm (4 MiB, 5 módulos) | shm → consumidores | ativo, cycle ~26.962 | shm escreve seu canal | host/serviço | região própria, read-only workspace |
| 3 | NSH gêmeo (`omnimind_gemelo_observer.bin`) | shadow/gemelo → leitores | publicado false/frame 0 no snapshot | motor/NSH | observação | writable true, publicação explícita |
| 4 | `dodecatiad_live.json` (integration-loop, 12 casas) | integration-loop → workspace/admissibility/shm/erika | ativa, cycle ~73.769/73.732 | integration-loop escreve; leitores leem | Dodecatíade/phi/psi | producer único, sha/freshness, qdrant off |
| 5 | `dodecatiad_live.json` (gemelo, sovereign_primary) | gemelo → shadow/consumo | cópia cycle ~26.017, canonical sovereign_primary | gemelo escreve | fallback federação | contract not_canonical_but_present, collision check |
| 6 | `bus.sqlite` tópicos | 14 daemons + erika → consumidores | ativo (253.875 eventos/514.259 acks/7 cursores) | cada produtor escreve; consumidores cursors/acks | comunicação durável | bus.sqlite WAL, seq/cursor, ack |
| 7 | `erika.llm`/`erika.subject_process` | erika_server → integration-loop | ativa (686/686) | erika escreve; loop lê | feedback `daemon_erika_llm`/chi/drift | observação, não bloqueia ciclo |
| 8 | `llm_coupling_events` | erika_server → gemelo runtime DB | ativa (686) | erika escreve | trilha de acoplamento LLM | SQLite/control DB |
| 9 | subject_process SQLite | erika_server → subject DB | ativa | erika escreve | enunciation/mimicry/retention | fail open se lock |
| 10 | mps.bin 64×5120 | llama cb_eval → t0_prefill_gate/mps-export | ativa, 1.310.720 B, meta “64 5120” | llama escreve; leitores leem | T0 axis/action/export | fail-open se pesos/mps ausentes |
| 11 | `OMNI_SERVER_STEER_BIN` | operador → llama patched | **não definido** | steering bin/meta | altera ativações | não ativo; steer_state ausente |
| 12 | `OMNI_SERVER_MPS_BIN` | operador/llama → T0/export | definido (`/root/.local/share/omnimind/mps/mps.bin`) | llama/mps | caminho de ativações | validação de shape/meta |
| 13 | borromean_tpm_gate phase3_active | admissibility → registry/TPM local | ativo, write_authority=true/read_only=false | admissibility escreve proposta local | poda 1 linha, ΔH −0.607364, L1 0.24, eligible | invariants, denied_by, decision; não escreve workspace/dodeca |
| 14 | `OMNI_DODECATIAD_LIVE` | operador → admissibility/workspace/shm | não definido (paths default) | sobrepõe leitura/escrita conforme crate | federação | dois writers são risco |
| 15 | `OMNI_MESH_STATE`/`OMNI_MESH_VECTOR` | operador → workspace/mesh | não definidos | redirecionam caminho/estado | malha | validação de schema |
| 16 | `OMNIMIND_BUS_DB`/`OMNIMIND_RUN_ROOT` | operador → bus/state | padrões | reambia localização | isolamento/backups | path safety |
| 17 | `OMNI_GEMELO_DB`/`OMNI_GEMELO_SHM` | operador → erika/supervisor/shadow | defaults distintos (runtime DB vs shadow DB/SHM) | respective donos | gêmeo/controle | não confundir bancos |
| 18 | `OMNI_KERNEL_TERNARY_WRITE/READ` | erika/supervisor → `/proc/omnimind/ternary*` | write `/proc/.../ternary`, read `..._state` **inexistente** | erika escreve/lê | ternary/simulado | procfs; readback ok=false se ausente |
| 19 | `OMNI_ACT_VEC_DIR`/`OMNI_SERVER_MPS_BIN` | erika/llama → export | act dir default; mps definido | erika/llama | NPZ/mps | allowed roots/size |
| 20 | `ERIKA_UPSTREAM_URL`/`ERIKA_MODEL_ID`/`ERIKA_CTX_SIZE` | operador → erika/llama | 8098/erika-qwen35-27b-live/8192 | config | chat/contexto | fail 502 se upstream cair |
| 21 | `ERIKA_PREFILL_GATE`/`OMNI_CONTENT_POLICY_ENFORCE` | operador → erika | 1/1 | política/T0 | hard refusal/prefill | fail-open no gate, fail-closed na política conforme flag |
| 22 | `OMNI_INTERSUBJECTIVE_THINK`/metadata | cliente → erika | opcional | prompt | modo intersubjetivo | opt-in |
| 23 | `OMNI_ERIKA_API_TOKEN(_FILE)`/REQUIRE_AUTH/ALLOW_INSECURE | operador → erika | loopback auto-auth; não valor documentado | auth | acesso | fail-closed fora de loopback |
| 24 | `watchdog_incidents.jsonl`/`backup_alert.json`/bus `watchdog.incident`/`backup.alert` | watchdog/backup → auditoria | ativos | escrevem incidente/alerta | visibilidade | redaction, cooldown |
| 25 | backup sources/destino | backup_supervisor → storage privado/remoto | ativo, alerta ok | escreve backup/manifesto | recuperação | redaction, 2 válidos, lock |
| 26 | `OMNI_T0_PROBE_WEIGHTS`/`config/t0_probe_weights.json` | operador → t0 gate | presente (weights) | leitura | classificação T0 | fail-open se ausente/shape |
| 27 | `config/content_policy.json` | operador → erika | presente | leitura | política | versão/policy_id |
| 28 | `runtime_config/steer_state.json` | steer/operador → erika `/erika/steer/status` | **ausente** | leitura/escrita por ferramentas de steer | status de steer | ausência = status indisponível |
| 29 | possível: `erika.llm` como gate/modulação | erika → loop/workspace | hoje só métrica/feedback | requer contrato | modulação | não implementado; evitar lock |
| 30 | possível: steering → T0/policy | llama/mps/steer → erika | não | requer bin/restart | ação | validação de confiança/limites |

### 5.2 Detalhes críticos

**Borromean TPM / Phase 3.** O estado vivo é `mode=phase3_active`, `write_authority=true`, `read_only=false`, `decision=eligible_for_commit`, `mutated=true`, `rows_modified=1`, `l1_delta_total=0.24`, `entropy_before_bits=0.607364`, `entropy_after_bits=-0.0`, `entropy_delta_bits=-0.607364`, `blocked_transitions=2`, `survival_invariants_preserved=true`, `denied_by=[]`. O TPM mutado é `{operational: {collapsed:0, degraded:0, operational:1}}`. Isso é **poda local do candidato/proposta**, não reescrita do frame do workspace. A correção `1814104` habilitou write_authority e ligou o gate; `83c5f87` trocou o proxy de 3 estados por TPM empírico de superdaemon. O `service.json` mostra o snapshot de inicialização antigo, mas as flags de autoridade estão true/false conforme descrito.

**OMNI_SERVER_STEER_BIN.** É a entrada opcional do binário de steering consumido pelo llama-server patchado; `build_steer_matrix.py` gera o bin/meta. No ambiente atual **não está definido** e `runtime_config/steer_state.json` não existe, portanto steering não está ativo e `/erika/steer/status` não tem estado. `OMNI_SERVER_MPS_BIN` **está definido** e aponta para o `mps.bin` de 64×5120, usado pelo T0 gate/export.

**Modulação affect/consciousness.** O fluxo existente é: afeto computa `affect.frame` → integration-loop consome no bus e injeta `daemon_erika_llm` quando há eventos LLM; workspace consome mesh/dodeca e publica frame; consciousness lê workspace/mesh/affect e publica coerência/Phi; admissibility lê normas do frame. Modulação por LLM é **indireta** (eventos/telemetry), não uma escrita condicional de LLM no estado afetivo. Possível modulação direta exigiria contrato explícito (campo, autoridade, versionamento) e não deve ser inferida.

**Bus.** 253.875 eventos, 514.259 acks e 7 cursores no snapshot. Tópicos e contagens: `cn.state` 52.088; `integration.cycle` 52.088; `ternary.trit` 28.352; `affect.frame` 28.341; `bayesian.phi` 28.327; `consciousness.core` 28.313; `mesh.464d` 27.684; `iit.phi` 7.338; `erika.llm` 686; `erika.subject_process` 686. Origens: integration-loop 104.178; ternary 28.352; affect 28.341; bayesian 28.328; consciousness 28.314; mesh 27.685; iit 7.339; erika_server 1.372. Cursores para integration-loop, mesh, affect, bayesian, consciousness, ternary, iit.

**OMNIHOT1.** Workspace 8 MiB/16 módulos/~1,55 MB payload, cycle ~11.115, sha verified; shm 4 MiB/5 módulos/694 B frame, cycle ~26.962, verified; NSH do gêmeo separado (0 B/publicado false no snapshot). O formato é `OMNIHOT1/gzip+json/SHA-256`, offset 0, reader `omnimind_shm::read_omnihot1_file`.

**Dodecatíade.** Integração: cycle ~73.769, 12 casas + sinônimos (83 chaves), phi 8,8785 nats, psi 0,55504, sigma 0,54736, epsilon 0,37340, omega 0,75, coherence 1,0/1,0, single_thread_cohesion, writer 1, qdrant disabled, Parquet 1 linha/ciclo, JSONL/SQLite grandes. Gêmeo: cópia cycle ~26.017, canonical sovereign_primary, contract fallback, `not_canonical_but_present`, freshness 0, main_state ausente, collision false. Workspace adiciona sinthoma 0,6675436275 (13ª casa, informativa) e precedence `mixing_allowed=false`.

---

## 6. LLM: arquitetura do cérebro e por que o núcleo não depende dele

### 6.1 O que o LLM faz e o que não faz

- **Faz:** gera texto/embeddings via GGUF em `:8098`; `erika_server` usa a saída para chat, telemetry/NPZ, T0 gating (com `mps.bin`), subject-process e headers de acoplamento. É a camada cognitiva/semântica.
- **Não faz:** não é o scheduler, não escreve `state.sqlite` dos daemons, não publica `dodecatiad_live.json`, não calcula Phi/IIT, não substitui os 14 daemons. O `erika_server` é proxy/controle, não motor de inferência.
- **Onde os eventos cruzam:** `erika.llm`/`erika.subject_process` no bus → integration-loop (`daemon_erika_llm`, chi_eff/drift); `llm_coupling_events` no gemelo runtime DB; subject-process SQLite; NPZ/telemetry.

### 6.2 Por que o sistema opera sem modelo ativo

1. **Cada daemon é autocontido:** estado local, algoritmo local, heartbeat local; não há socket para LLM nem dependência de biblioteca de inferência.
2. **O bus é transportador, não oráculo:** ciclos prosseguem mesmo sem eventos `erika.*`; eventos LLM são agregados e não falham o ciclo.
3. **Endpoints de controle são determinísticos:** `/kernel/ternary`, `/daemon/tick`, `/production/state`, `/machine/state`, `/erika/status`, knowledge catalog/schema/search (busca local) funcionam sem upstream; só chat/pré-preenchimento dependem.
4. **Falha é contida:** upstream cai → 502 no chat; T0 skip em erro; subject-process falha aberta; watchdog não usa LLM por padrão; backup/watchdog seguem.
5. **Contraevidência atual:** `llama-server` está carregado e `/v1/models` responde; portanto “sem modelo ativo” é uma propriedade do **núcleo**, não uma afirmação de que nenhum GGUF está na memória. Se o modelo for descarregado/encerrado, o comportamento acima se mantém para o núcleo.

### 6.3 Matriz de dependência LLM

| Componente | Depende de LLM? | Se LLM cair | Observação |
|---|---|---|---|
| 14 daemons | Não | continuam | sem chamadas; bus/workspace/SHM seguem |
| erika_server chat | Sim (proxy) | 502 no chat; demais endpoints OK | T0/prefill também falham/skip |
| erika_server não-chat | Não | continuam | leitura/controle |
| gemelo-daemon/shadow | Não | continuam | motor nativo |
| MCP | Não | continuam | read-only |
| watchdog | Não (triagem opcional) | continuam; sem `erika_triage` | `--triage-llm` off |
| backup_supervisor | Não | continuam | I/O/redaction |
| llama-server | Sim (é o LLM) | n/a | modelo/processo |

### 6.4 Acoplamentos LLM→sistema possíveis vs existentes

- **Existentes:** chat → telemetry/NPZ → `discharge_turn`/subject_process → `llm_coupling_events`/subject DB; chat → `erika.llm` bus → integration-loop `daemon_erika_llm`; mps.bin → T0 gate → headers/403; llama → mps.bin → `omnimind-mps-export` (possível/aux).
- **Possíveis, não implementados ou condicionais:** steering (`OMNI_SERVER_STEER_BIN`) alterar ativações e T0; `erika.llm` como gate de módulo (evitar; hoje é métrica); LLM escrever dodeca/workspace (não recomendado; producer único); usar hidden states como Φ (proibido por precedence/mixing); MCP expor inferência (não; MCP é read-only).
- **Regra:** LLM pode **contribuir** com metadados/telemetry/semântica, mas não pode **autoritar** estado estrutural sem política, assinatura e auditoria.

---

## 7. Supervisão, recuperação e backup

### 7.1 Watchdog: comportamento e estado

- Ciclo de 30 s; checa 14 daemons na ordem alfabética; PID de `service.pid`; `metrics.json` atualizado/status; stale >120 s; `failed`; `degraded` 3 ciclos consecutivos; cooldown 60 s por daemon; reinício com args da spec e `--state-dir` (shadow inclui `--project-root run/gemelo`; kernel-core pode receber `OMNI_GEMELO_DB`); renice −5 em integration-loop/workspace/kernel-core/mesh; incidente no bus/JSONL; `/health` erika; `backup_alert.json` false.
- Owd: 16 incidentes históricos, todos `process_dead` (PIDs 31.383–430.989), último 02:40:38; último check 14 healthy/erika_ok true. A reinicialização da admissibility em 03:00:40 (build 83c5f87a76df) não está no trecho final do JSONL; pode ser outra supervisão/manual. Isso não invalida o estado vivo (3 ciclos, operational).
- Efeitos colaterais: reinício zera contadores do run; `service.json` pode ficar com build antigo; logs acumulam; backup não é afetado.

### 7.2 Backup: política, redaction e retenção

- Intervalo 30 min; 2 válidos; local sempre; remoto só se upload habilitado e destino disponível; verificação de árvore/SHA; staging 0700; manifesto com counts/sources/restore_paths/missing/errors/warnings; `_RESTORATION_POINT.json`; report em `reports/`.
- Redaction por tipo: texto (tokens/IPs/caminhos/PIDs), SQLite (API + redaction + verificação), Parquet (pyarrow; fallback avisa), NPZ (verificação), binário (scan múltiplas codificações; recusa com achado e sem override).
- Exclusões protegem WAL/SHM/logs/segredos/target/venv; retenção não apaga inválidos/local_only; falha de upload é local_only + exit 1 + alerta (fail-closed); lock evita concorrência.
- Estado: alerta ok; processo ativo e possivelmente copiando grandes volumes (integration-loop 6,6 GB); conferir `_RESTORATION_POINT.json` e manifesto antes de assumir ponto válido.

### 7.3 `supervisor_erika.py` (contexto do gêmeo)

Script de supervisão do par gemelo-daemon + erika_server (profiles, kernel plan, circuit breaker, health by DB freshness, restart/systemd, env privado, status/once/audit). Não está em execução no snapshot (o erika roda via uvicorn direto e o gemelo-daemon não tem processo). Documentar evita confundir “sem processo” com “falha”: o motor pode ser invocado sob demanda.

---

## 8. Verificação reprodutível

Comandos de leitura (sem escrita/secrets):

```bash
# heartbeat/estado dos 14
for d in /root/.local/share/omnimind/run/*/; do
  [ -f "$d/metrics.json" ] || continue
  python3 - "$d" <<'PY'
import json,sys,os
d=sys.argv[1]
j=json.load(open(os.path.join(d,"metrics.json")))
print(os.path.basename(d.rstrip('/')), j.get("pid"), j.get("build"), j.get("status"), j.get("cycles_ok"), j.get("last_cycle"), j.get("updated_at"))
PY
done

# processos/portas
ps -eo pid,lstart,args | grep -E 'omnimind-.*(service|daemon)|uvicorn|llama-server' | grep -v grep
ss -ltnp | grep -E ':8081|:8098'

# health
curl -s http://127.0.0.1:8081/health
curl -s http://127.0.0.1:8098/v1/models | head -c 800

# bus (só contagens/topics)
python3 - <<'PY'
import sqlite3
c=sqlite3.connect('file:/root/.local/share/omnimind/run/bus/bus.sqlite?mode=ro', uri=True)
print(c.execute('select count(*) from bus_events').fetchone()[0])
print(c.execute('select topic,count(*) from bus_events group by topic order by 2 desc').fetchall())
print(c.execute('select origin,count(*) from bus_events group by origin order by 2 desc').fetchall())
print(c.execute('select daemon,last_seq from bus_cursors').fetchall())
PY

# tabelas/parquet por serviço
for s in admissibility affect bayesian consciousness iit integration-loop kernel-core mesh septenary shadow shm ternary vector workspace; do
  echo "== $s"; sqlite3 "/root/.local/share/omnimind/run/$s/state.sqlite" ".tables" 2>/dev/null
  find "/root/.local/share/omnimind/run/$s" -name '*.parquet' | wc -l
done

# watchdog/backup
tail -3 /tmp/omnimind_watchdog.log
cat /root/.local/share/omnimind/run/backup_alert.json
tail -3 /root/.local/share/omnimind/run/watchdog_incidents.jsonl
```

Expectativas observadas: 14 `operational` (admissibility com 3 ciclos após restart), erika `/health` ok com `kernel_read_exists=false`, llama `/v1/models` com o modelo, bus ~253k eventos/514k acks/7 cursores, watchdog 14 healthy, backup alert ok.

---

## 9. Limitações, lacunas e riscos

1. **Gêmeo sem processo persistente:** `omnimind-gemelo-daemon` não está ativo; shadow reporta `failover_engaged=true` e usa `tick_once`/motor interno. Se a intenção é daemon 54 residente, falta supervisão/inicio (e possível decisão de mode/auto-failover).
2. **Kernel ternário:** `/proc/omnimind/ternary_state` não existe; `/health` reporta `kernel_read_exists=false`. `/kernel/ternary` usa fallback simulado; `/kernel/ternary/write` pode retornar `ok=false` (“read path unavailable”) ou falhar ao escrever em procfs, conforme permissão/ambiente. Não tratar como kernel nativo válido.
3. **Steering:** `OMNI_SERVER_STEER_BIN` não definido e `runtime_config/steer_state.json` ausente; `/erika/steer/status` não tem estado. T0 gate funciona via mps.bin/weights, mas steering não.
4. **service.json obsoleto:** após restarts, `service.json` pode não refletir build/PID; use `metrics.json`/ps. Admissibility é o caso claro.
5. **Contadores por run:** ciclos reiniciam; não somar metrics de runs diferentes para “total de máquina”.
6. **IIT:** Φ* é reimplementação numérica exata em janela curta, não Φ canônico/PyPhi nem medida de consciência; ceiling é MI total, não limite absoluto de Φ.
7. **Consciência:** coerência federada com writers 12/11/1; Phi multi-informação gaussiana com escala 15 nats; não é experiência relatada.
8. **NSM:** ausente por falta de tripla <T,I,F> publicada; o daemon explicitamente não inventa.
9. **Dodecatíade:** duas fontes (integration-loop canônica e gemelo sovereign_primary) com cycles diferentes; contrato detecta not_canonical/collision, mas convivência exige regra de autoria. Sinthoma é informativa (13ª casa), não conta nas 12.
10. **Tamanho/retention:** integração-loop 6,6 GB (Parquet 4,2 GB, SQLite 1,1 GB, JSONL 691 MB), consciousness 2,6 GB, gemelo 2,8 GB, admissibility 2,2 GB, bayesian 1,6 GB, mesh 1,5 GB, kernel-core 1,1 GB. Backup mantém 2 válidos; verifique espaço e o que está incluído/excluído. Bus 1,3 GB (possivelmente WAL) — conferir checkpoint/VACUUM e política.
11. **Qdrant desativado**; vector é Parquet-only. GPU é opcional para afeto/vector; L4 está ocupada (~71% VRAM) pelo LLM, o que pode competir com cargas.
12. **Segurança:** não colar tokens/segredos em logs/docs; se aparecer, rotacionar. O backup redige, mas a fonte pode conter dados sensíveis; valide escopo. O MCP é read-only, mas clientes podem pedir SQL/SQLite com allowed roots; mantenha allowlist.
13. **Watchdog:** não gerencia erika/backup (alert-only); reinício é do daemon monitorado; `--triage-llm` é opcional e loopback-only. Não use para kill/restart arbitrário.
14. **Lacuna de acoplamento:** não há evento de bus para mudanças de gate/TPM na admissibility (não implementado neste ciclo); não há escrita de `steer_state` por ferramenta observada; não há consumer direto de `llm_coupling_events` pelos daemons. Essas são lacunas, não falhas do núcleo.

---

## 10. Anexos

### Anexo A — Manifesto: 14 serviços (resumo)

| Crate/service | Run_id | DB | Métricas | Args | Aux |
|---|---|---|---|---|---|
| omnimind-integration-loop | integration-loop | state.sqlite WAL | metrics.json | `--ticks 0 --interval-ms 500` | — |
| omnimind-workspace-core | workspace | state.sqlite WAL | metrics.json | 1000 ms | — |
| omnimind-shm | shm | state.sqlite WAL | metrics.json | 1000 ms | — |
| omnimind-kernel-core | kernel-core | state.sqlite WAL | metrics.json | 1000 ms | engines-service, freud10d-loader |
| omnimind-mesh | mesh | state.sqlite WAL | metrics.json | 1000 ms | — |
| omnimind-admissibility | admissibility | state.sqlite WAL | metrics.json | 2000 ms | — |
| omnimind-affect | affect | state.sqlite WAL | metrics.json | 1000 ms | — |
| omnimind-bayesian | bayesian | state.sqlite WAL | metrics.json | 1000 ms | — |
| omnimind-consciousness | consciousness | state.sqlite WAL | metrics.json | 1000 ms | — |
| omnimind-iit | iit | state.sqlite WAL | metrics.json | 2000 ms | — |
| omnimind-septenary | septenary | state.sqlite WAL | metrics.json | 1000 ms | — |
| omnimind-shadow | shadow | state.sqlite WAL | metrics.json | 1000 ms + full-twin + project-root gemelo | gemelo-daemon, mps-export |
| omnimind-ternary | ternary | state.sqlite WAL | metrics.json | 1000 ms | — |
| omnimind-vector | vector | state.sqlite WAL | metrics.json | 1000 ms | — |

Cranos sem serviço (library/binding, `not_applicable`): ipc, negentropy, telemetry, refusal, py, snapshot, service-cli, bus, daemon-core, phenomenology, dl-core/fit/stats/dyn/bo/pde/mcda, cn-bridge, cn-ledger, qbf-live.

### Anexo B — Bus: tópicos/origens/cursores (snapshot)

Ver §5.2. Contagens são instantâneas e crescem; cursores para 7 daemons.

### Anexo C — Snapshot compacto de metrics (valores-chave)

| Serviço | Status | Ciclos | Domínio-resumo |
|---|---|---|---|
| admissibility | operational | 3 (run novo) | gate phase3_active/eligible, entropy −0.607364, registry 10/12/6/4/394, NSM absent |
| affect | operational | 28443 | frame28 norm 2.1144/entropy 3.8719, 4 absent, membrane 64 |
| bayesian | operational | 28431 | ELBO −12.1845, PCA k3 1.0, Phi* 5.8573/0.05424, window 64/8 |
| consciousness | operational | 28417 | Phi 10.6682 nats/0.7112, coherence 0.47542, 12 writers/11/1, 12 modules |
| iit | operational | 7366 | Phi* 0.0152909 exact, MIP [5], ceiling 1.18439 no hit, max 0.57195 |
| integration-loop | operational | 73274 | phi 0.59190, psi 0.55504, 7 modules, standby false, hnos 5211.54 |
| kernel-core | operational | 23767 | core/engines/cycle_duration, engine_metrics ~5.1M |
| mesh | operational | 27783 | 464d/15 blocks, contracts ok, norm_ratio ~1, map10d |
| septenary | operational | 28130 | RSI [0.018/0.9787/0.2045], shadow `-+-+0--`, thermo 0.7736 born |
| shadow | operational | 26046 | twin 25990, failover engaged, advisory_hold, NSH 0/published false |
| shm | operational | 27021 | own frame 694 B/5 modules, workspace read-only 16 modules |
| ternary | operational | 28455 | 15 trits/14 zero/1 neg, checksum −4782969, membrane 64 fidelity 1 |
| vector | operational | 23555 | 23514 rows/32d, 23553 parts, recall@3 0.3333, parquet_only |
| workspace | operational | 11139 | 16 modules, mesh 27631, dodeca 73732/73769, phi 8.8785, hot 22174 publishes |

### Anexo D — Glossário breve

- **OMNIHOT1:** frame binário comprimido com SHA-256 em SHM.
- **NSH:** shared memory do observador do gêmeo (`omnimind_gemelo_observer.bin`).
- **Borromean TPM gate:** gate de poda/transtições de TPM com três condições (R/S/I) e autoria Phase 3.
- **write_authority:** permissão de escrita local limitada na proposta/registry, não em estado de terceiros.
- **cb_eval:** patch do llama-server que exporta hidden states para `mps.bin`.
- **T0 gate:** classificador pós-prefill (max_tokens=1) sobre mps.bin + escalares.
- **bus_cursors/acks:** posição consumida e confirmação por daemon no barramento.
- **Phase 3 (3a-O):** poda local de TPM com invariantes e decisão explícita.
- **Sinthoma:** 13ª casa informativa (malkuth), não uma das 12.

---

**Fim do Manual Técnico e Portal Constitutivo — OmniMind Native (v1.0).**
