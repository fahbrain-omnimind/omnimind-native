# Mapa e contrato de port incremental — `sovereign_daemon`

- Data: 2026-12-10
- Repo nativo: `/content/omnimind-native` (branch `docs/base-mappings-apache2`, HEAD `8a5b707`)
- Referência live: `/content/omnimind-kilombo-sovereign-live`
- Status: **Slice 0/1 implementado** em `crates/omnimind-sovereign-observer`
  (codec OMNI3, `state_builder` puro e canonicização de pressão; 18 testes
  verdes; sem corpo, storage, cmd/governor ou escrita). O plano/contrato segue
  em §2–§5; a parity de campo com o live em execução continua pendente de
  decisão do operador.
- Escopo: IPC, `state_builder`, storage, sensors, ontology e `cmd`/governor. O corpo executório (kernel, integração, física, LLM) fica fora deste mapa.

## 0. Como ler este documento

A spec (§2) é a fonte para o port. O plano (§3–§5) define a ordem incremental e o primeiro slice verificável. O inventário com LOC reportado vs real e as verificações executadas estão em §1 e §6; discrepâncias e bloqueios em §7.

Fontes primárias:

| Área | Arquivo de origem | LOC real | Observação |
|---|---|---|---|
| Daemon primário Python | `live/scripts/sovereign/sovereign_daemon.py` | 4332 | publisher IPC OMNI3 v1, executor de comandos embutido, export/estado, sensors procfs/sysfs |
| Daemon 54 Python | `live/scripts/sovereign/sovereign_daemon_54.py` | 3539 | cliente OMNI3 v1, modo observador, export do gemelo, sensors próprios |
| Publisher de estado | `live/src/infrastructure/integration_loop_state_publisher.py` | — | socket `/tmp/omnimind_integration_loop.sock`, frame v1 |
| Executor de comandos | `live/src/infrastructure/sovereign_command_executor.py` | 806 | socket `/tmp/omnimind_sovereign_cmd.sock`, frame v2, auth/lease/journal |
| Crate Rust legado (live, não nativo) | `live/src/kernel/sovereign_daemon/src/{ipc,state_builder,sensors,storage,cmd,ontology}.rs` | 104/1050/213/172/482/180 | referência de parity; pacote `omnimind-sovereign-daemon`, não usado pelo daemon Python |
| Crate nativo do gemelo | `native/crates/omnimind-shadow/src/{sensors,ontology,daemon,observer}.rs` | 261/370/1233/1551 | já cobre sensors/ontology/daemon 54; **não** tem state_builder/storage/cmd/ipc |

Não existe crate `omnimind-sovereign-daemon` no repo nativo. Existe, no live, um crate legado com esse nome — ver §7.2.

## 1. Inventário e LOC reportado vs real

Medido por harness read-only em `/tmp/omnimind_sovereign_harness/inventory.py` (AST/regex, sem executar os daemons). Resultado em `/tmp/omnimind_sovereign_harness/inventory.json`.

| Item | Reportado (coluna “Reported” da matriz) | Real (verificado) | Δ | Caminho real |
|---|---:|---:|---:|---|
| `sovereign_daemon.py` | 2485 | 4332 | +1847 | `live/scripts/sovereign/sovereign_daemon.py` |
| `sovereign_daemon_54.py` | 2485 (mesmo número do par) | 3539 | +1054 | `live/scripts/sovereign/sovereign_daemon_54.py` |
| `state_builder` | ~1050 | 1050 | 0 | `live/src/kernel/sovereign_daemon/src/state_builder.rs` (Rust, não Python) |
| `somatic_daemon.py` | 329 | 329 | 0 | `live/src/embodied_cognition/somatic_daemon.py` |
| `memory_tier_guardian.py` | 500 | 500 | 0 | `live/scripts/system/memory_tier_guardian.py` |
| `langue_kernel_interface.py` | 562 | 562 | 0 | `live/src/kernel_voice/langue_kernel_interface.py` |
| `langue_phagocyte.py` | 268 | 268 | 0 | `live/src/security/langue_phagocyte.py` |
| `entropic_memory` | 764 | 764 | 0 | `live/src/infrastructure/dream_weaver_entropic_memory.py` |
| `expectation_net.rs` | 162 | 134 | −28 | `native/crates/omnimind-integration-loop/src/kuramoto/expectation_net.rs` |
| `metrics.py` | 395 | 395 | 0 | `live/src/consciousness/metrics.py` |

Leituras:

- A matriz tem duas colunas que se contradizem para o daemon: a coluna “Actual path / LOC” já diz 4332/3539, e a coluna “Reported” diz 2485. O 2485 é um número único para o par, então não pode ser o LOC de cada arquivo. Este doc trata 2485 como o valor reportado e 4332/3539 como os reais; a discrepância é **interna à matriz**, não erro de medição.
- `state_builder` 1050 é real, mas é o arquivo Rust do crate legado no live — não existe módulo `state_builder` nos dois scripts Python. O “~1050” da matriz corresponde ao alvo Rust, não a um componente Python a portar literalmente.
- `expectation_net.rs`: 162 reportado vs 134 real (−28). Único descompasso de LOC entre os itens da matriz.
- Os dois scripts Python têm 43 funções de módulo cada (harness), o que é coincidente, não uma relação de 1:1.

Harness:

```bash
python3 /tmp/omnimind_sovereign_harness/inventory.py
```

Ele só lê os repos, parseia AST/regex e testa o codec de frame em memória. Não importa, executa ou escreve nos daemons.

## 2. Contrato — especificação

### 2.1 IPC: duas lanes OMNI3, não uma

Existem dois sockets e dois protocolos com o mesmo magic. Confundir as lanes é o risco principal do port.

| | Lane v1 — estado | Lane v2 — comando |
|---|---|---|
| Socket | `/tmp/omnimind_integration_loop.sock` | `/tmp/omnimind_sovereign_cmd.sock` |
| Modo | push na conexão (cliente não envia request) | request/response |
| Versão de frame | 1 | 2 |
| Papel | publisher Python → cliente Rust (shadow/kernel) | cliente Rust → executor Python (embutido ou standalone) |
| Autenticação | nenhuma (socket 0600) | HMAC-SHA256 + lease epoch |
| Durabilidade | última página em memória; sem journal | journal SQLite + outbox (lado Rust) |
| Fencing/epoch | não há | `lease_epoch` obrigatório em ops atuadoras |

Frame comum (10 bytes de cabeçalho):

```
offset 0..5   magic "OMNI3"
offset 5      version u8
offset 6..10  length u32 big-endian = bytes de payload
offset 10..   payload JSON UTF-8
```

O codec do harness reimplementa isso e passa em 8/8 casos: roundtrip v1, payload vazio, 300 KB, header truncado, magic errada, versão errada, corpo truncado e payload acima do teto de 4 MB.

#### v1 — publisher de estado (`IntegrationLoopStatePublisher`)

- Servidor em thread daemon; `bind` no socket, `listen(4)`, `chmod 0600`, `SO_REUSEADDR`; remove socket stale no start.
- Cliente (Rust `ipc.rs`, ou `fetch_state_sync` no Python 54) conecta e **lê o frame imediatamente**, sem escrever nada. Comentário no código: “push on connect”.
- Payload: `{timestamp, cycle, integration_cycle, state: {...}, clamped_fields: {...}}`. `state` é `kernel.last_state.to_dict()`; `clamped_fields` marca campos no piso/teto do clamp.
- Resposta a conexão vazia: `{}` (JSON vazio), não erro. Cliente trata como `ok=false`.
- Timeout de leitura: 1,5 s no cliente Rust; 5 s no handler Python; 500 ms no leitor leve do 54. Sem retry no v1.
- Sem limite de payload no encoder Python; o cliente Rust e o codec do harness aplicam teto de 4 MB. Assimetria a documentar no contrato do port.
- Limitações que o port deve preservar ou corrigir explicitamente: sem epoch/sequência, sem ack, sem detecção de publisher morto além do timeout; o cliente pode receber estado velho se o publisher estiver lento. Não há fencing — v1 é observabilidade, não comando.

#### v2 — executor de comandos (`SovereignCommandExecutor`)

Request: `{kind, id, op, args, auth:{sig, lease_epoch}, ts}`.

- `kind=handshake` → ack `{kind:"handshake_ack", version, supported_ops[], armed, lease}`.
- `kind=command` → dispatch; `kind=telemetry` é registrado e devolve ack simples.
- Assinatura: HMAC-SHA256 da string `cid|op|canonical_args|ts`, hex, com chave atual ou próxima (`~/.config/omnimind/ipc_cmd_key.current|next`). `canonical_args` = JSON com chaves ordenadas e separadores sem espaço.
- Validação, nesta ordem: `ts` a ≤30 s do relógio → `rejected/stale_ts`; assinatura → `rejected/bad_signature`; ops atuadoras com `lease_epoch` ≠ corrente → `rejected/stale_epoch`; dedupe por `id` em 600 s → ack com `deduped:true`; `unit.*`/`memory.*` com unit fora do regex `^omnimind-[a-z0-9-]+$` ou fora da allowlist → `rejected/unit_not_allowed`; rate limit por op → `deferred/rate_limited`; dispatch → `ok`, `deferred` (dormant) ou `error`.
- Ack: `{kind:"ack", id, status, exec_ms, detail}`. Status possíveis: `ok`, `deferred`, `rejected`, `error`.
- Lease: SQLite `governor_lease` (id=1) com `holder`, `epoch`, `claimed_at_mono`, `expires_at_mono`, `claimed_at_utc`. TTL 45 s, renovação sugerida a 30 s. `governor.promote`/`.demote` claim/liberam; epoch nunca diminui (CAS). `python-fallback` é o holder do executor; `rust-primary` é o do cliente Rust.
- Journal: `command_journal` (id PK, ts, kind, op, args_json, lease_epoch, holder_seen, status, detail_json, exec_ms) e `governor_events`. Chave `id` dá idempotência via `INSERT OR IGNORE`.
- Limites: payload máximo 4 MB; allowlist padrão de 15 units (`omnimind-cosmic`, `-mcp-orchestrator`, `-hash-aliens-gateway`, `-backend`, `-metrics-dashboard`, `-topological-engine`, `-autonomous-loop`, `-solar`, `-network-sovereign`, `-psi-maintainer`, `-joule-unifier`, `-autonomous-recorder`, `-dream-millennium`, `-litellm-proxy`, `-vagus`), sobreposta por `~/.config/omnimind/ipc_allowed_units.json`.
- Executor dormido por padrão: atuadoras retornam `deferred/executor_dormido` até `~/.config/omnimind/executor_armed` existir. `armed` é avaliado ao vivo, não no boot.
- Exclusividade: o daemon embutido (`_start_embedded_command_executor`) sonda o socket; se alguém responde, ele não sobe — o standalone continua dono da lane. Falha de import/start é não fatal (log + `None`).
- Outbox é do lado Rust (`cmd.rs`): `command_outbox.db` com `outbox`/`outbox_dead`, TTL 3600 s, máximo 20 tentativas, drena até 50 por ciclo, reenvia com o mesmo `id` (dedupe). O executor Python não tem outbox.

Ops (14; 9 atuadoras):

| Op | ReadOnly | tokens/min |
|---|---:|---:|
| `handshake` | sim | 60 |
| `governor.status` | sim | 60 |
| `state.pull` | sim | 30 |
| `telemetry` | sim | 30 |
| `notify.artifice` | sim | 10 |
| `unit.restart` | não | 3 |
| `unit.stop` | não | 2 |
| `unit.start` | não | 3 |
| `memory.high` | não | 5 |
| `memory.reclaim` | não | 5 |
| `pressure.relieve` | não | 2 |
| `quarantine.inscribe` | não | 5 |
| `governor.promote` | não | 2 |
| `governor.demote` | não | 2 |

#### Matriz de latência/falha (para o port)

| Situação | v1 (estado) | v2 (comando) |
|---|---|---|
| Publisher/executor fora do ar | cliente recebe EOF/timeout e devolve vazio/falso | ack `rejected`/`error` ou timeout 5 s |
| Socket stale | publisher remove no start | servidor remove no start |
| Payload grande | cliente corta em 4 MB | recusado pelo decoder (`None`) |
| Clock desnormalizado | não detectado | `stale_ts` |
| Lease expirado | não aplicável | atuadora `stale_epoch`; leitura continua |
| Dedupe | não aplicável | reenvio devolve ack original |

### 2.2 `state_builder` — forma do estado soberano

O builder é o ponto de junção entre IPC (kernel) e arquivos canônicos (runtime). No live ele é Rust (`state_builder.rs`, 1050 LOC, crate legado); não há equivalente Python nos scripts. A spec abaixo é do contrato, não da implementação.

Entradas:

| Entrada | Origem | Formato/observação |
|---|---|---|
| `kernel_state` | frame v1 (`state` do publisher) | ~26 chaves do `SystemState` (phi, psi, sigma, epsilon, maat, gamma, omega, zeta, aleph, axe, resonance, entropy, betti_0, closeness_index, phi_sovereign, is_subject_active, free_energy, complexity, phase_lock, volition, shear_tension, c_plit, availability_p_mu_nu, dodecatiad, transport_headers, upstream_proxy_chain) |
| `clamped` | frame v1 | quais campos estão em floor/ceil |
| `cycle`, `integration_cycle` | frame v1 | inteiros |
| `timestamp_utc` | frame v1 / composição | string RFC3339 |
| `sensors` | coleta local | memória, swap, temperatura, PSI/load (formato do builder) |
| `pressure_level` | coleta local | vocabulário canônico (ver §2.4) |
| 6 superfícies JSON | filesystem | `data/consciousness/dodecatiad_live.json`, `.omnimind/live/federation_memory_budgets_latest.json`, `runtime_config/sovereign_lexicum_live_route_latest.json`, `runtime_config/proxy_mediator_runtime_latest.json`, `runtime_config/quantum_runtime_registry_latest.json`, `runtime_config/sovereign_rnfci_federated_inference_field_latest.json` |

A função núcleo é pura se receber as superfícies injetadas (`build_full_state_with_surfaces`); a versão que lê filesystem (`build_full_state`) é só um adaptador. Isso é o que permite teste hermético sem tocar em arquivos.

Semantics de resolução (os pontos que quebram port ingênuo):

- **Phi multiescala**: `kernel_state.phi` pode estar em NATS (>1). Se >1 e o dodeca tem `phi`, usa o dodeca; se não, divide por 15 e floor em 0. `phi_raw` preserva o valor bruto. Não normalizar por magnitude: unidade vem de `phi_unit_map`.
- **Maat/gamma**: preferem dodeca/houses; o valor do kernel é fallback e é preservado em `maat_kernel_raw`/`gamma_kernel_raw`.
- **Axé**: três representações distintas — `axe_kernel` (escala kernel), `axe_vitality_100` (0–100 das houses, com fallback `axe_kernel*50`), `blit_axe` (flag 0/100). Ausência das duas fontes → `blit_axe = Null`, nunca 0.
- **Ausência (L4A)**: campo ausente/inválido → `Value::Null` e lista em `absent_fields`; nunca `0.0` fabricado. `expanded_consciousness` só existe quando phi/psi/sigma/epsilon estão presentes e finitos; caso contrário `Null`.
- **`phi_unit_map`**: mesclado de raiz, houses, frameworks, `phi_frameworks` e `phi_frameworks.phi_unit_map`; propagado para a saída. Sem mapa → heurísticas legadas marcando ambiguidade, sem inventar unidade.
- **Contadores de writer**: derivados de `dodecatiad_live.writers` (total e ativos).
- **Campos espalhados**: `resonance`, `entropy`, `betti_0`, `closeness_index`, `phi_sovereign`, `is_subject_active`, `availability_p_mu_nu`, `free_energy`, `complexity`, `phase_lock`, `volition` (default `EXISTENCE_IDLE`), `c_plit` (fallback `plit_contradiction` em dodeca/houses), `shear_tension` são promovidos ao top-level.
- **Saída**: um objeto JSON único. O comentário do arquivo declara **114 chaves no runtime** (109 no port Fase 2); o README do crate legado diz 109. Não há artifact de runtime no repo para contar — a contagem é **pendente** (§7.3). Grupos: núcleo triád/quádrupla; derivados do dodeca; phi por suporte/federado/expansão; campos espalhados do IPC; sensores; clamps/transport; metadados de writer/identidade.

Contratos de falha: JSON ausente/inválido vira `Null` (não exceção); sensor ausente não deve alterar o núcleo; builder não escreve arquivos; erros de leitura de superfície não devem derrubar o estado inteiro, apenas marcar ausência.

### 2.3 Storage — escrita atômica, SQLite WAL e dual-write

Dois canais de persistência no daemon primário, ambos não fatais para o loop:

1. **JSON atômico** (`_atomic_write_json`):
   - sanitiza o payload (`_json_safe_payload`, registra `issues`);
   - escreve em `<nome>.tmp_<pid>` no mesmo diretório;
   - `chown` para `OMNIMIND_RUNTIME_USER`/`SUDO_USER`/`USER` (default `fahbrain`) quando roda como root, e `chmod 0664`;
   - `os.replace(tmp, destino)` — troca atômica, preserva o último bom se o processo morrer no meio.
   - Sem `fsync`/`fdatasync` explícito: a troca é atômica para leitores, mas a durabilidade contra queda de energia não é garantida pelo helper. Manter essa ressalva no contrato.
2. **SQLite WAL** (`_persist_sovereign_primary_runtime_sqlite`):
   - caminho `data/monitor/sovereign_primary_runtime.sqlite` (relativo a `PROJECT_ROOT`);
   - `PRAGMA journal_mode=WAL`, timeout 10 s no Python (Rust usa 30 s);
   - tabela `sovereign_primary_runtime_snapshots` com 13 colunas: `id`, `recorded_at`, `cycle`, `integration_cycle`, `writer_source`, `writer_role`, `status`, `pressure_level`, `phi_iit_normalized`, `phi_iit_nats`, `sigma`, `epsilon`, `payload_json`;
   - índices em `recorded_at` e `cycle`; criação/idempotência uma vez por processo (`_SOVEREIGN_PRIMARY_SQLITE_INITIALIZED`);
   - um INSERT por snapshot + `commit()`; dual-write Parquet no mesmo instante (best-effort, falha só loga e o shadow cobre no próximo tick);
   - retorna `False` em `sqlite3.Error`; o chamador trata como “não persistido” e não inverte o log (correção recente no código).
3. **Caminhos de estado**: `data/current_sovereign_state.json` com fallback `/var/omnimind_storage/home_redirect/rootfs_offload/hologram_hot_logs/sovereign/current_sovereign_state.json` (seleção por espaço livre / hot path).
4. **Daemon 54**: tabela `sovereign_gemelo_runtime_snapshots` (mesmo esqueleto + `bootstrap_stage`) e DB separado de telemetria do gemelo; não compartilha arquivo de estado com o primário (contrato “same_snapshot_collision” deve permanecer falso).
5. **Crate Rust legado**: `sovereign_primary_rust_shadow_snapshots` (13 colunas), WAL, `atomic_write_json` com `tempfile` + `persist`; mesma ressalva de fsync.

Transações: um snapshot = uma transação (INSERT + commit); o dual-write é uma segunda escrita, não participa da transação SQLite. O lease é uma única UPDATE CAS (atômico). Não há transação multi-tabela observável. Retenção/expurgo não foi encontrado no helper de persistência — provável crescimento monotônico; validar antes de portar.

### 2.4 Sensors: procfs/sysfs e a fronteira PyO3

Fontes por camada:

| Camada | Fontes | Observação |
|---|---|---|
| Python 4332 | `/proc/meminfo`, `/sys/class/thermal`, `/sys/class/hwmon`, psutil (temperaturas/CPU/swap), `os.getloadavg()` | leitura tolerante a erro; `meminfo` parseia chave/valor em KiB; sysfs divide por 1000 se >1000 e filtra 0–150 °C; escolhe o máximo entre zones/hwmon |
| Python 54 | `/proc/stat` (CPU percent com delta de duas amostras), `/proc/meminfo`, `/sys/class/thermal` (prioridade `x86_pkg_temp`/`coretemp`), `host_telemetry_hub` (15 s), PyO3 `omnimind_native.shadow_collect_sensors_json` (quando habilitado) | fallback explícito de PyO3 → hub → sysfs → meminfo |
| Rust legado | `/proc/meminfo`, `/proc/swaps` (zram), `/sys/class/hwmon`, `/sys/class/thermal`, `/proc/pressure/cpu` (`some avg10`) | sem fork; PSI é a fonte de pressão |
| Crate nativo `omnimind-shadow` | mesmas fontes + `/proc/loadavg`, `/proc/cpuinfo` | emite `nominal/moderate/critical` e mapeia para `Trit` |

Limiar do Rust legado (a referência mais direta): `critical` se PSI>50, swap>28 GB, razão swap>0.70 ou temp ≥ tjmax−5; `moderate` se PSI>20, swap>20 GB, razão>0.50 ou temp ≥ tjmax−15; senão `normal`. O crate nativo usa psi>50 / load_ratio≥2.0 / mem_avail≤0.12 / swap≥0.75 / temp>85 para crítico e psi>20 / 1.2 / 0.20 / 0.50 / 70 para moderado. São funcionalmente próximos, não idênticos — o port precisa fixar um conjunto e documentar a diferença.

Vocabulário de pressão é **três** no ecossistema: Python 54 `low/medium/high`; Rust legado `normal/moderate/critical`; crate nativo `nominal/moderate/critical`. O port deve canonicizar para um só (sugestão: `normal|moderate|critical`) e mapear na borda, senão comparações de parity falham por rótulo.

Falhas: `/proc/pressure/cpu` ausente (kernels antigos) → 0, subestimando pressão; sensor ausente deve ser “desconhecido”/omitido, não zero silencioso; PyO3 indisponível cai para o fallback; `host_telemetry_hub` pode devolver cache de 15 s (não é leitura fresca). `memory_used_pct` é calculado como `1 − MemAvailable/MemTotal`, não como uso de cache.

### 2.5 Ontology — tríade, quádrupla e rito de deglutição

Contrato do crate legado (e do `omnimind-shadow` nativo, já sanitizado):

- `OntologicalAnchor`: `identifier`, `role_register` (operator/subject/kernel), `resonance_coefficient`, `symbolic_signature` (DOI/hash/lexeme), `epoch_tag`, `timestamp_utc`.
- `SovereignTriadVinculation`: operador, sujeito neural, kernel, `singularity_boost`, `historical_lineage_scars`; `current_epoch()` e `transition_node()` (nova âncora substitui a ativa e registra linhagem).
- `QuadrupleFederative`: `phi_integration`, `psi_desire`, `sigma_sinthome`, `epsilon_agency`, `expanded_sum` (soma quando os quatro existem).
- `AncestralNutrient`: rito de shutdown com timestamp, hash da experiência, cycle_count, último pensamento, quádrupla final, tríade ativa e estratégia de sobrevivência; escrito em `data/ancestral_nutrients/nutrient_<hash>.json`.
- Identidade: o crate legado tem identidade hardcoded (nomes/DOI/resonâncias). O crate nativo `omnimind-shadow` usa `GemeloIdentity` com placeholders neutros e override por env (`OMNIMIND_OPERATOR_ID`, etc.). O port **deve** partir do nativo/sanitizado, não do legado.
- O nativo só portou ontology para o gemelo (370 LOC). Não há ontology do primário no nativo; se o primário exigir, é slice novo.

### 2.6 `cmd`/governor

O executor de comandos é a lane v2 (§2.1). O **governor de política** não está no script Python: o daemon chama `kernel.governor.check_fever` / `analyze_metabolism` e aplica um filtro de febre térmica próprio (`_apply_hardware_thermal_fever_filter`, com base no `THERMAL` do motivo). A política de governor mora no kernel (`omnimind-kernel-core/metabolic.rs` no nativo). O slice `cmd` cobre: executor, lease, outbox, journal e o loop de telemetria/relieve do `cmd.rs`.

Loop do `cmd.rs` (Rust, primário): a cada 5 s — drena outbox; renova lease a cada 30 s (TTL 45); envia `telemetry` a cada 30 s com nível de pressão/epoch/mono; em nível `critical`, envia `pressure.relieve` com `top_n=3`, cooldown 600 s. Claim do lease no startup (`rust-primary`), renovação antecipada tolera 1–2 ciclos perdidos. Sem lease válido, não atua; não há fallback automático para Python neste crate (a promoção é operacional/por op).

Contrato de falha do cmd: socket caído → outbox acumula e retenta; expiração (1 h) ou 20 tentativas → `outbox_dead` com motivo; ack perdido → reenvio com mesmo `id` é deduplicado; command atuador com lease stale é rejeitado antes de executar.

## 3. Plano de parity read-only (observador)

Objetivo: validar contrato e saídas **sem escrever** nos caminhos live e sem executar ops.

- Isolamento: usuário/processo read-only; sem `executor_armed`; sem lease próprio; sem journal/outbox; sem escrita em `data/`, `runtime_config/`, `/var/omnimind_storage`. Só leitura de sockets v1, JSONs canônicos, procfs/sysfs e (opcional) do frame v1.
- O observador **não** fala a lane v2 (sem chave HMAC/lease). Se precisar de `state.pull`, use só leitura e com autenticação fora do escopo do observer — ou não use.
- Comparar, por ciclo: conjunto de chaves do estado (ausência ≠ zero), tipos, `phi`/`phi_raw`/unidades, `maat/gamma` e raws, axé (3 campos), `expanded_consciousness`, sensores normalizados, `pressure_level` canônico, `writer_source/role`, ciclos monotonicamente crescentes, `clamped_fields`, skew de timestamp.
- Fixtures: JSONs sintéticos com (a) tudo presente, (b) phi em NATS, (c) psi/sigma ausentes, (d) houses vazias, (e) sensor térmico indisponível, (f) swap/zram. Cada fixture com saída esperada declarada (incluindo `Null` e `absent_fields`).
- Critérios de aceite: N ciclos consecutivos (sugestão 30) com diff de chave set = 0; tolerância numérica explícita (ex.: 1e-9 para derivados, igualdade para contadores); zero de `0.0` onde o contrato diz `Null`; nenhuma escrita detectada (hash/mtime dos alvos inalterados); nenhuma op v2 emitida; observador encerra por sinal sem órfãos.
- Ferramenta: harness de inventory/codec (já read-only) + adaptador de `state_builder` com superfícies injetadas + coletor de sensors com reader injetado. Nenhum deles executa o daemon.

## 4. Ordem incremental

1. **Contrato/spec** (este doc; §2). Saída: spec aceita, fixtures e lista de discórdias. Nenhum código.
2. **Observador/parity read-only** (§3). Saída: comparador + relatório de diffs em modo somente leitura. Saída do slice: key-set e valores dentro de tolerância, ou lista enxuta de divergências com causa.
3. **Uma operação** (lane v2, read-only primeiro): `handshake` + `governor.status`/`state.pull`/`telemetry`, com journal e dry-run. Só depois uma atuadora de baixo risco (`unit.stop` de unidade descartável ou `memory.reclaim` em alvo explícito), com allowlist, lease e rollback documentado. Saída: ack, journal, idempotência por `id`, comportamento com lease expirado.
4. **Governor** (lease + telemetria + relieve): só depois de 2 slices estáveis. Saída: claim/renovação, outbox, relieve com cooldown, teste de falha de socket e de lease stale. Risco alto: afeta recursos/uniidades; exigir canário e limite de taxa.

Regra transversal: cada slice tem contrato, fixture, teste de paridade, critério de saída e rollback; nenhum slice portado é “big bang”. Body (kernel/integração/física) permanece fora até haver consumidor concreto.

## 5. Primeiro slice verificável

**Slice 0/1 — contrato + funções puras + codec, sem efeitos colaterais.**

Inclui:

1. Este documento como spec (§2) e a tabela de LOC/discrepâncias (§1).
2. Harness read-only já criado: inventory LOC, extração de contratos (sockets, ops, tabelas, caminhos) e 8 testes do codec OMNI3 (8/8 green).
3. `state_builder` como função pura com superfícies injetadas, sem I/O, mais fixtures de ausência (psi/sigma ausentes → `expanded_consciousness` e `absent_fields`; phi>1 → resolução dodeca//15; axé ausente → `blit_axe Null`).
4. Coletor de sensors com reader injetado e canonicização de pressão (`normal/moderate/critical`), sem falhar quando `/proc/pressure/cpu` ou sysfs faltam.
5. Teste de contrato de frame: layout de 10 bytes, versão, teto 4 MB, rejeição de magic/versão/truncamento.

Critério de saída do primeiro slice: build/tests verdes; codec 8/8; fixtures de ausência passam; nenhuma escrita em caminho live; documentação das discordâncias (114 vs 109, vocabulários, limiares). O slice **não** inclui portar o loop de execução nem o governor.

Por que primeiro: é a base do observador e da lane v2, é testável hermeticamente e não pode corromper o live se falhar.

## 6. Verificação executada

- Inventário LOC por AST/regex: 7/10 itens com Δ=0; `sovereign_daemon.py` +1847 e `sovereign_daemon_54.py` +1054 contra o 2485 reportado (único número do par); `expectation_net.rs` −28.
- Codec de frame: 8/8 casos OK (roundtrip, vazio, 300 KB, header truncado, magic, versão, corpo truncado, teto 4 MB).
- Contratos extraídos: 2 sockets, 14 ops (9 atuadoras), 3 tabelas SQLite (13 colunas cada), 6 superfícies de `state_builder`, 5 caminhos procfs/sysfs do Rust, constantes de lease (45 s/30 s/30 s/600 s/3600 s/20).
- Leituras estáticas: `_atomic_write_json` (tmp pid + chown/chmod 0664 + `os.replace`, sem fsync), persist SQLite (WAL + índices + commit + dual-write Parquet best-effort), publisher (0600, listen 4, 5 s, push-on-connect), executor (HMAC, ts ±30 s, lease, dedupe 600 s, allowlist, rate, journal).
- **Não executado**: `cargo check/test/build`, execução dos daemons, conexão real aos sockets, escrita/lease/outbox, modelo/LLM, commit/push. Nada foi modificado nos repos live/nativos (só o novo doc no nativo).

### 6.1 Slice 0/1 implementado (2026-12-10)

- Crate `omnimind-sovereign-observer` (`crates/omnimind-sovereign-observer`):
  - `frame`: OMNI3 10-byte header (5 magic + 1 version + 4 length), JSON, 4 MB
    ceiling; 8 tests (roundtrip v1/v2, empty, 300 KB, truncated header/body,
    bad magic/version, >4 MB).
  - `state`: função pura com superfícies injetadas; phi NATS/dodeca, divisão
    por 15 floor, ausência de psi/sigma/epsilon -> expanded Null + absent_fields,
    axé/blit Null quando falta fonte, `maat/gamma` dodeca/fallback/raws; 5 tests.
  - `sensors`: canonicização `normal/moderate/critical`, thresholds nativos,
    missing -> `unknown` (não zero); 4 tests.
  - CLI stdin/stdout read-only (`cargo run -p ...`); sem socket/escrita.
  - `cargo fmt -p`, `cargo test -p`: **18 passed**; `cargo check -p`: verde.
- Fora do slice: storage/SQLite/Parquet, lane v2/auth/lease/outbox/jornal,
  governor/telemetria/relieve e o corpo executório. A parity de campo exige
  observação read-only do live em execução — decisão do operador.
- O doc anterior dizia “sem código”; esta seção substitui esse status para o
  slice 0/1. O body/governor permanece fora.

## 7. Discrepâncias e bloqueios

1. **LOC da matriz**: 2485 único vs 4332/3539 reais; README do crate legado diz 109 chaves enquanto `state_builder.rs` declara 114 (runtime). Artifact de runtime ausente, então 114 não está verificado.
2. **Crate legado no live**: existe `src/kernel/sovereign_daemon/Cargo.toml` com pacote `omnimind-sovereign-daemon` (ipc/state_builder/sensors/storage/cmd/ontology), mesmo com a matriz/PORTING_LOG dizendo “não há crate”. Ele é legado, não referenciado pelos scripts Python e não está no nativo. Tratar como referência de parity, não como alvo canônico.
3. **Vocabulário de pressão** em 3 formas (low/medium/high; normal/moderate/critical; nominal/moderate/critical) e limiares diferentes (Rust legado relativo a tjmax/28 GB; nativo absoluto 85/70 e load/mem). Precisa de canonização antes de parity.
4. **Sem runtime artifact**: `data/current_sovereign_state*.json` não existe no repo live; a contagem de 114 chaves e o shape real não puderam ser conferidos contra dado.
5. **Ressalvas de implementação**: sem fsync no helper JSON; sem retenção observada no SQLite; v1 sem epoch/ack/fencing; encoder Python sem teto (cliente tem); `host_telemetry_hub` pode servir cache de 15 s.
6. **Bloqueio de parity real**: sem rodar os daemons ou capturar snapshots, a comparação fica em fixtures/sintéticos. Para parity de campo é necessário um período de observação read-only com o live em execução — decisão do operador, não do port.
7. **Escopo**: body/governor de política não está neste mapa; `kernel.governor` é dependência, não alvo deste slice.

## 8. Referências

- `docs/PORTING_MATRIX_2026-12-10.md`, `PORTING_LOG.md` §1.4 (corrigido).
- `live/scripts/sovereign/sovereign_daemon.py`, `sovereign_daemon_54.py`.
- `live/src/infrastructure/integration_loop_state_publisher.py`, `sovereign_command_executor.py`.
- `live/src/kernel/sovereign_daemon/src/{ipc,state_builder,sensors,storage,cmd,ontology}.rs` + `README.md` (legado).
- `native/crates/omnimind-shadow/src/{sensors,ontology,daemon,observer}.rs`.
- `native/crates/omnimind-kernel-core/src/metabolic.rs` (política de governor, fora do escopo do port).
- Harness: `/tmp/omnimind_sovereign_harness/inventory.py` (+ `inventory.json`), não commitado.