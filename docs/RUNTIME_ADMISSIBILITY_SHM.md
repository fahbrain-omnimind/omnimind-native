# Runtime: admissibilidade (`omnimind-admissibility`) e canal SHM (`omnimind-shm`)

Serviços completos da onda 2 para o runtime nativo do OmniMind, conforme
`docs/RUNTIME_CONTRACT.md`. **Fonte de verdade do algoritmo: kilombo**
(`admissibility_registry.py`, `admissibility_observer.py`,
`admissibility_federation.py`); não há Qdrant, não há baseline/dado do i5 e
não há stub no caminho principal.

- `omnimind-admissibility-service` — observa fontes reais, avalia o espaço
  admissível `A_h` (registry/observer/federation READ-ONLY), grava SQLite WAL +
  `metrics.json` + lake Parquet (1 partição/ciclo).
- `omnimind-shm-service` — mantém um **canal `OMNIHOT1` próprio**
  (`/dev/shm/omnimind_shm_service.bin`, nunca o do workspace), com round-trip
  real `write_omnihot1_file` → `read_omnihot1_file` (SHA-256), SQLite WAL e
  `metrics.json`; o canal do workspace é **observado somente-leitura**.

Ambos: processo próprio, CLI `--ticks/--interval-ms/--state-dir/--once/--status`,
SIGTERM/SIGINT graciosos (exit 0, métricas finais), retenção total no DB.

---

## 1. Admissibilidade (`crates/omnimind-admissibility`)

### 1.1 O que é avaliado (e de onde vem)

O registry do kilombo consome quatro entradas. Cada uma é **medida** de uma
fonte real desta máquina; ausência vira `null`/`absent` + motivo:

| entrada do registry | fonte real | como é medida |
|---|---|---|
| pesos de precisão → contadores de desativação | frame `OMNIHOT1` do workspace (`/dev/shm/omnimind_workspace.bin`) | norma L2 de cada módulo publicado; só módulos com nome de componente admissível (`innovation`, `surprise`, `relevance`, `trauma`, `excess`, `regulatory`, `sinthome`, `delta`, `psi`, `embedding_psi`) entram — nenhum nome é reinterpretado |
| indeterminacy neutrosófica → ativação de faces | `dodecatiad_live.json` da federação (`/tmp/omnimind/run/integration-loop/federation/dodecatiad_live.json`) | as 12 faces (`phi`, `psi`, `sigma`, `epsilon`, `lambda_vibration`, `blit_axe`, `plitogenic_contradiction`, `aleph_resonance`, `maat_balance`, `omega_teleology`, `gamma_flow`, `zeta_void`) lidas das casas; `I = |x_t − x_{t−1}| / (|x_t| + |x_{t−1}|)` entre leituras consecutivas |
| causalidade → pathways | séries medidas por ciclo (normas de módulos + casas + `/proc`) | correlação de Pearson `source[t−1] → target[t]`, emitida só com ≥ 8 pares finitos; **não é teste F de Granger** (documentado no `domain`) |
| latências rizomáticas → z-score | latências reais das leituras (frame, dodecatíade, `/proc`) | `update_from_rizomatic` do kilombo (log1p + L2 + z-score), `z` só a partir de 8 amostras |

A telemetria `/proc` (`stat`, `meminfo`, `loadavg`, `uptime`) é sempre real e
alimenta os canais de acoplamento e o domínio `host`; campos indisponíveis
ficam `null` + `unavailable` com motivo (ex.: primeira amostra de CPU).

Triplas `<T,I,F>` não são publicadas por nenhuma fonte do runtime ⇒ NSM fica
`null` com `reason` explícito; **não se inventa NSM**.

Limiares: defaults do i5 (`activation=100`, `deactivation=200`,
`granger_persistence=50`, `rizo_z_threshold=3.0`, `weight_floor=1e-3`,
`indeterminacy_high=0.7`) — sobrescrevíveis por flags para calibração/teste
(`--activation-threshold`, `--deactivation-threshold`,
`--granger-persistence`, `--rizomatic-z-threshold`). A avaliação é READ-ONLY:
nunca aplica mudanças à execução; transições reais geram proposta shadow
`observe_only` no ledger JSONL da federação.

### 1.2 CLI

```bash
omnimind-admissibility-service [--ticks N] [--interval-ms MS] [--state-dir PATH]
    [--shm-path PATH] [--shm-offset N] [--shm-max-bytes N]
    [--dodecatiad-live PATH] [--activation-threshold N]
    [--deactivation-threshold N] [--granger-persistence N]
    [--rizomatic-z-threshold F] [--once] [--status] [-h]
```

`--ticks 0` (padrão) = infinito; `--once` = 1 ciclo; `--status` imprime JSON e
sai **sem escrever** (só aceita flags de caminho).

### 1.3 Estado e persistência

`/tmp/omnimind/run/admissibility/`:

| arquivo | conteúdo |
|---|---|
| `state.sqlite` (WAL, `synchronous=NORMAL`) | `service_runs`, `service_metrics`, `admissibility_cycles`, `service_state` |
| `metrics.json` (`.tmp`+fsync+rename) | schema mínimo do contrato + `domain` medido |
| `admissibility_state.json` | snapshot atômico de `A_h` + contadores (retomada) |
| `admissibility_registry_history.<writer>.jsonl` | histórico append-only de `A_h` |
| `admissibility_ledger.jsonl` | ledger de propostas da federação (só quando há transição) |
| `parquet/admissibility_cycles/dt=YYYY-MM-DD/run=<run>/part-NNNNNN.parquet` | 1 partição por ciclo, schema versionado `omnimind-admissibility-cycle/v1`, SNAPPY, round-trip lido no próprio ciclo |

`admissibility_cycles` guarda história, `changed`/motivo, tamanhos ativos,
candidatos, NSM/z, entradas medidas (JSON), frame verificado (ciclo/módulos/
SHA-256), ciclo da dodecatíade/casas, verificação do Parquet, duração e motivo.
A coluna `parquet_verified` **não** existe na partição Parquet: uma partição não
pode afirmar a própria leitura; a verificação fica no SQLite/`metrics.json`.

`metrics.json`:

```json
{"service":"omnimind-admissibility-service","status":"operational","pid":400955,
 "cycles_total":3,"cycles_ok":3,"cycles_failed":0,"last_cycle":3,"last_success":true,
 "domain":{"registry":{"history_length":4,"changed":false,"change_reason":"no_change",
   "active":{"components":10,"faces":12,"heads":6,"operators":4,"pathways":2}},
   "frame":{"verified":true,"cycle":267,"module_count":14,"sha256":"9fd2ab54…"},
   "dodecatiad":{"present":true,"cycle":747,"houses_count":58},
   "indeterminacy":{"status":"real"},"precision_weights":{"status":"absent","reason":"…"},
   "nsm":{"aggregate":null,"status":"absent","reason":"…"},
   "rizomatic":{"z":null,"window":3,"reason":"janela rizomática < 8 amostras"},
   "granger_coupling":{"status":"absent","pairs":0,"reason":"menos de 8 pares…"},
   "latencies_ms":{"frame_read_ms":363.79,"dodecatiad_read_ms":0.52,"host_proc_read_ms":0.30},
   "parquet":{"partitions":3,"rows_total":3,"verified_roundtrip":true}}}
```

Honestidade: `status=operational` exige pelo menos uma fonte real de `A_h`
(frame verificado **ou** dodecatíade presente) e Parquet verificado; frame
ausente/torto ⇒ `degraded` com o motivo; tudo o que não foi medido é `null` +
`reason`.

---

## 2. Canal SHM (`crates/omnimind-shm`)

### 2.1 Canal próprio, não o do workspace

- Canal do serviço: `/dev/shm/omnimind_shm_service.bin` (região 4 MiB,
  offset 0). `--shm-path` pode mudar, mas `ServiceConfig::validate()` **rejeita**
  o canal canônico do workspace (`/dev/shm/omnimind_workspace.bin`) e qualquer
  caminho que canonicalize para o canal configurado do workspace.
- Canal do workspace: observado somente-leitura
  (`--workspace-shm-path`, default `/dev/shm/omnimind_workspace.bin`), reportado
  em `domain.workspace_channel`; nunca é escrito (teste compara bytes antes/
  depois).
- Cada ciclo publica 5 módulos medidos: `host.cpu`, `host.ram`, `host.load1`,
  `host.uptime_days`, `service.cycle`.

### 2.2 Round-trip real

1. `write_omnihot1_file(path, offset, region, cycle, module_count, payload)`
   (frame `[OMNIHOT1][header_len][payload_len][header][gzip json]`, SHA-256 do
   payload comprimido).
2. `read_omnihot1_file` no mesmo caminho, verificando: ciclo do header == ciclo
   do serviço, `module_count` == nº de módulos, `payload.cycle` == ciclo,
   nº de módulos do payload, e SHA-256 recomputado == header.
3. Falha em qualquer passo ⇒ `verified=false`, ciclo `degraded` com motivo,
   linha persistida `ok=0` (não se esconde falha).

### 2.3 CLI e estado

```bash
omnimind-shm-service [--ticks N] [--interval-ms MS] [--state-dir PATH]
    [--shm-path PATH] [--shm-offset N] [--shm-max-bytes N]
    [--workspace-shm-path PATH] [--workspace-max-bytes N] [--once] [--status]
```

`/tmp/omnimind/run/shm/`: `state.sqlite` (WAL: `service_runs`,
`service_metrics`, `shm_frames`, `service_state`), `metrics.json`,
`service.json`. `shm_frames` guarda por ciclo: status/ok, ciclo/módulos/bytes/
SHA-256 do frame, região, verificação, host (CPU/RAM/load), canal do workspace
(presente/ciclo/módulos/SHA), duração e motivo.

`metrics.json`:

```json
{"service":"omnimind-shm-service","status":"operational","cycles_total":3,
 "cycles_ok":3,"cycles_failed":0,"last_cycle":3,"last_success":true,
 "domain":{"frame":{"path":"/dev/shm/omnimind_shm_service.bin","own_channel":true,
   "cycle":3,"module_count":5,"frame_bytes":581,"verified":true,
   "sha256":"5f2b222c…","reader":"omnimind_shm::read_omnihot1_file",
   "writer":"omnimind_shm::write_omnihot1_file"},
   "workspace_channel":{"present":true,"verified":true,"cycle":268,
     "module_count":14,"access":"read_only"},
   "host":{"ncpu":12,"cpu_util":1.0,"mem_used_fraction":0.2893,"load1":38.89,
     "unavailable":{}},
   "channel_modules":["host.cpu","host.ram","host.load1","host.uptime_days","service.cycle"]}}
```

---

## 3. Testes

```bash
CARGO_TARGET_DIR=/tmp/omnimind/target-agent-l cargo test -p omnimind-admissibility
CARGO_TARGET_DIR=/tmp/omnimind/target-agent-l cargo test -p omnimind-shm
CARGO_TARGET_DIR=/tmp/omnimind/target-agent-l cargo build --release \
    -p omnimind-admissibility -p omnimind-shm --bins
```

Cobertura nova (além dos testes de lib existentes):

- admissibilidade (35 lib + 5 serviço = 40):
  - `three_ticks_persist_db_metrics_and_parquet` — 3 linhas em
    `admissibility_cycles`, 42 em `service_metrics`, 3 partições Parquet,
    `cycles_total=3`, `history_length=4`, `degraded` com motivo quando não há
    frame/dodecatíade, WAL, run fechado.
  - `status_is_read_only_and_reports_db_lake_and_frame` — `read_only=true`,
    `writes=0`, contagens do DB/lake/frame e **nenhuma** mutação no `state_dir`.
  - `real_frame_precision_weights_deactivate_component_and_ledger_transition` —
    frame `OMNIHOT1` real com `delta` de norma `1e-4 < weight_floor`; 2 ciclos
    com `deactivation_threshold=2` ⇒ `changed=true`,
    `precision_weighter_deactivation:delta(2steps)`, `active_components=9`,
    proposta shadow no ledger, linha Parquet `changed=1`.
  - `sigterm_terminates_infinite_mode_with_exit_zero` — binário real, SIGTERM
    após ~0,9 s ⇒ exit 0, `run.status=terminated`, `ended_at` no DB.
  - `once_flag_equivalent_via_service_single_tick`.
- shm (10 lib + 5 serviço = 15):
  - `three_ticks_publish_own_channel_db_and_metrics` — 3 linhas em
    `shm_frames`, 36 em `service_metrics`, frame legível (ciclo 3, 5 módulos,
    SHA-256 do header == payload), região = offset+max, run fechado.
  - `start_rejects_workspace_channel_as_own_channel` — canal do workspace é
    rejeitado antes de criar estado.
  - `workspace_channel_is_observed_read_only_and_never_rewritten` — bytes do
    canal do workspace idênticos antes/depois; canal próprio com ciclo do
    serviço; producer do workspace preservado.
  - `status_is_read_only_and_verifies_live_channel` — `read_only=true`,
    `writes=0`, `frame_live.verified=true`, nada criado/reescrito.
  - `sigterm_terminates_infinite_mode_with_exit_zero`.
  - `own_channel_defaults_and_validation`, `payload_has_five_modules_and_real_host_fields`.

Resultado: `40 passed; 0 failed` (admissibilidade) e `15 passed; 0 failed`
(shm). Build release: exit 0 (`Finished release profile in 4m 02s` na primeira
compilação das dependências; incrementos ~30 s).

---

## 4. Smoke real (3 ciclos, fontes vivas desta máquina)

Workspace (ciclo 267, 14 módulos, SHA-256 `9fd2ab54…`) e federação (ciclo 747,
58 casas) estavam vivos durante o smoke; nenhum dado do i5 foi usado.

### 4.1 Admissibilidade

```text
$ omnimind-admissibility-service --ticks 3 --interval-ms 50 \
      --state-dir /tmp/omnimind/run/admissibility
[omnimind-admissibility-service] cycle=1 status=operational changed=false reason=no_change history=2 active={c:10,f:12,p:2} frame=true dodec=746 parquet=true dur_ms=239.603
[omnimind-admissibility-service] cycle=2 status=operational changed=false reason=no_change history=3 active={c:10,f:12,p:2} frame=true dodec=746 parquet=true dur_ms=257.834
[omnimind-admissibility-service] cycle=3 status=operational changed=false reason=no_change history=4 active={c:10,f:12,p:2} frame=true dodec=747 parquet=true dur_ms=384.856
done status=completed cycles=3 ok=3 failed=0 …
exit 0
```

DB (`sqlite3` via Python):

```
journal = wal
service_runs=1  service_metrics=42  admissibility_cycles=3  service_state=4
cycles: (1,operational,history=2,changed=0,no_change,frame_verified=1,frame_cycle=267,modules=14,parquet=1),
        (2,operational,history=3,…), (3,operational,history=4,…)
runs:   ('adm-18f08ae5218f8100-61e3b','completed', ended_at!=NULL)
```

`metrics.json`: `cycles_total=3`, `cycles_ok=3`, `frame.verified=true`,
`dodecatiad.cycle=747`, `houses_count=58`, `indeterminacy.status=real`,
`latencies_ms.frame_read_ms≈363.8`, `parquet.partitions=3`,
`parquet.rows_total=3`, `parquet.verified_roundtrip=true`,
`registry.history_length=4`, `change_reason=no_change` (limiares i5: 3 ciclos
não produzem transição; nada é forçado), `nsm.aggregate=null` com motivo,
`precision_weights.status=absent` com motivo (o frame do workspace publica
`dodeca.*`, `host_signal`, `workspace_state` — nenhum componente admissível).

`--status` (somente leitura), com SHA-256 de todos os arquivos antes/depois:

```
status=operational read_only=True writes=0 journal=wal cycles_total=3
tables={admissibility_cycles:3, service_metrics:42, service_runs:1, service_state:4}
frame_live={verified:True, cycle:267, module_count:14}
diff antes/depois: vazio (NO_WRITES)
```

Ciclo longo (12 ciclos) para exercitar janelas reais:

```
cycles=12 ok=12 status=operational history=13
rizomatic z=-1.1217 window=12        # z real, janela ≥ 8
granger_coupling status=real pairs=380
parquet partitions=12 rows_total=12 verified_roundtrip=true
```

SIGTERM no modo infinito (5 ciclos executados):

```
SIGTERM_EXIT=0
[omnimind-admissibility-service] sinal recebido: parando após 5 ciclo(s)
done status=terminated cycles=5 ok=5 failed=0
run={'status':'terminated','stopped_by_signal':True,'ended_at':…}
DB service_runs: ('terminated', ended_at!=NULL)
```

### 4.2 SHM

```text
$ omnimind-shm-service --ticks 3 --interval-ms 50 --state-dir /tmp/omnimind/run/shm \
      --shm-path /dev/shm/omnimind_shm_service.bin \
      --workspace-shm-path /dev/shm/omnimind_workspace.bin
[omnimind-shm-service] cycle=1 status=operational frame_cycle=1 modules=5 bytes=589 sha256=3b9d5d1b… verified=true workspace=268 dur_ms=363.601
[omnimind-shm-service] cycle=2 status=operational frame_cycle=2 modules=5 bytes=584 sha256=c2b60567… verified=true workspace=268 dur_ms=152.904
[omnimind-shm-service] cycle=3 status=operational frame_cycle=3 modules=5 bytes=581 sha256=5f2b222c… verified=true workspace=268 dur_ms=191.154
done status=completed cycles=3 ok=3 failed=0 channel=/dev/shm/omnimind_shm_service.bin
exit 0
```

Leitura independente pelo exemplo canônico do crate:

```text
$ read_omnihot1 /dev/shm/omnimind_shm_service.bin 0 4194304
{"verified":true,"magic":"OMNIHOT1","version":1,"encoding":"gzip+json",
 "cycle":3,"module_count":5,"payload_sha256":"5f2b222c703b9c3aaa2ead444a7d02bfdcec4c3b9c72f9ee5c55f9820f2ad325",
 "producer":"omnimind-shm-service",
 "modules":["host.cpu","host.load1","host.ram","host.uptime_days","service.cycle"],
 "payload_size":340}
```

DB: `journal=wal`, `service_runs=1`, `service_metrics=36`, `shm_frames=3`,
`service_state=4`; frames `(1,operational,ok=1,frame_cycle=1,modules=5,589B,
verified=1,workspace_present=1,workspace_cycle=268,reason=NULL)` … idem 2 e 3.
`metrics.json`: `domain.frame.verified=true`, `frame_bytes=581`,
`workspace_channel={present:true, verified:true, cycle:268, module_count:14,
access:"read_only"}`, `host.mem_used_fraction=0.2893`, `load1=38.89`.

`--status`: `read_only=True writes=0 journal=wal cycles_total=3`,
`frame_live={verified:true, cycle:3, module_count:5}`, `workspace_channel_live=
{present:true, verified:true, cycle:268, module_count:14}`; SHA-256 antes/depois
idênticos (NO_WRITES).

SIGTERM no modo infinito (6 ciclos):

```
SIGTERM_EXIT=0
[omnimind-shm-service] sinal recebido: parando após 6 ciclo(s)
run={'status':'terminated','stopped_by_signal':True}
DB service_runs: ('terminated', ended_at!=NULL)
```

Canal próprio vs workspace no `/dev/shm`: `omnimind_shm_service.bin` (4 MiB, do
serviço) e `omnimind_workspace.bin` (8 MiB, do workspace) coexistem; o teste de
serviço prova que o segundo não é reescrito.

---

## 5. Limites e honestidade

- O frame do workspace publica 14 módulos (`dodeca.*`, `host_signal`,
  `workspace_state`); nenhum é componente admissível, então o canal de pesos de
  precisão é `absent` **com motivo** (não se renomeia módulo para fingir
  componente). Quando um produto publicar `delta`/`trauma`/etc., o caminho já
  está pronto (teste com frame real cobre a desativação).
- NSM permanece `null` enquanto nenhuma fonte publicar triplas `<T,I,F>`.
- O acoplamento é um estimador defasado de Pearson, não um teste F de Granger;
  o campo `source` do `domain` diz isso literalmente.
- z rizomático só aparece com 8 amostras (paridade i5); antes disso, `reason`.
- O serviço de shm não publica no canal do workspace nem cria/Qdrant algum;
  Parquet não é emitido por ele porque o canal de troca dele é o próprio frame.
- Build/testes usam `CARGO_TARGET_DIR=/tmp/omnimind/target-agent-l`; nenhum
  commit/push foi feito.
