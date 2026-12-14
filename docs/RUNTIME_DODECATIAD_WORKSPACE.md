# Dodecatíade no SharedWorkspace (runtime nativo)

Status: **implementado** em `crates/omnimind-workspace-core/src/service.rs`
(caminho JSON e Parquet) com testes em
`crates/omnimind-workspace-core/tests/dodecatiad_workspace_ingestion.rs`.

Este documento descreve como o `omnimind-workspace-service` incorpora a
Dodecatíade na malha do `SharedWorkspace`: lê o snapshot de federação gravado
pelo `omnimind-integration-loop-service`, publica **cada uma das 12 casas**
como módulo vivo (`dodeca.<house>`) e persiste ciclo/proveniência em SQLite e
`metrics.json`.

## 1. Regra respeitada: cada máquina tem seu banco

- A fonte é o snapshot **desta** máquina em
  `/tmp/omnimind/run/integration-loop/federation/` (o loop lê `/proc`,
  `nvidia-smi`, cgroup e grava o estado local). Nenhum baseline de Dodecatíade
  do i5 é importado.
- `machine` sai do próprio documento quando ele traz o campo; caso contrário,
  vem de `/proc/sys/kernel/hostname` (máquina que está rodando). Se nem isso
  existir, o campo é `null` — nunca é inventado.
- Nada de Qdrant: JSON/Parquet/SQLite locais.

## 2. Entrada

| item | valor |
|---|---|
| env var | `OMNI_DODECATIAD_LIVE` |
| default | `/tmp/omnimind/run/integration-loop/federation/dodecatiad_live.json` |
| formatos | JSON (espelho canônico do loop) e Parquet (lake `dt=/part-*.parquet`) |
| leitura | 1 vez por tick (ciclo do workspace), com SHA-256 dos bytes lidos |

Resolução de caminho (`read_dodecatiad_live`):

1. caminho configurado é JSON → parse direto;
2. caminho configurado é `.parquet` → parte mais nova dentro dele;
3. caminho configurado é diretório → lake Parquet dentro dele;
4. JSON ausente → irmão `<stem>.parquet`, depois o lake ao lado do JSON
   (`<dir>/parquet/dodecatiad_live`, `<dir>/parquet`);
5. nada legível → `degraded` com motivo explícito (sem casas inventadas).

O Parquet é lido pelo `omnimind_vector::ParquetVectorStore` (dependência já
existente do crate; nenhuma crate nova). As partes do loop carregam as colunas
Neuro-Bio (`id/vector/payload/domain/collection/text`) **e** o payload completo
do snapshot (casas, `cycle`, Φ/Ψ/σ/ε, `writer_id`, `canonical_source`, `ts`,
`provenance=machine`, `build`).

## 3. As 12 casas

Ordem DKMS (`Phi Psi Sigma Epsilon Lambda Ax C_plit Aleph Mu Omega Gamma Zeta`),
expostas em `DODECATIAD_HOUSES`:

```
phi, psi, sigma, epsilon, lambda, axiom, kether, aleph, mu, omega, gamma, zeta
```

A 13ª casa/eixo (`Sinthome` ↔ chave de kernel `malkuth`) **não** é publicada
como módulo: ela é informativa e aparece em `domain.dodecatiad.sinthoma` e em
`metadata.sinthoma_value`. `DODECATIAD_SINTHOMA_HOUSE = "malkuth"`.

Cada casa vira o módulo `dodeca.<house>` (prefixo `DODECATIAD_MODULE_PREFIX`).

## 4. Contrato do módulo

Vetor de features (8 dims, normalizado para `embedding_dim` pelo workspace):

| # | feature |
|---|---|
| 0 | valor da casa (Φ dividido pelo teto de 15 nats; demais já em [0,1]) |
| 1 | fração do ciclo da federação (`cycle % 1000 / 1000`) |
| 2 | Φ IIT normalizado (quando presente) |
| 3 | Ψ |
| 4 | σ |
| 5 | Ω |
| 6 | índice da casa / 12 |
| 7 | presença (1.0) |

Metadados gravados em cada módulo (`write_module_state`):

```json
{
  "source": "dodecatiad_live",
  "status": "real",
  "house": "phi",
  "house_index": 0,
  "value": 8.878521735832347,
  "value_units": "nats",
  "cycle": 1510,
  "machine": "9f75c1cff230",
  "writer_id": "omnimind-integration-loop-service",
  "dodecatiad_writer_id": "omnimind-integration-loop-service",
  "producer": "omnimind-workspace-service",
  "phi": {"nats": 8.878521735832347, "normalized": 0.59190144905549, "status": "proxy", "provenance": "energy_continuity_proxy_not_iit"},
  "psi": {"value": 0.5550399086090586, "unit": "normalized[0,1]", "status": "real"},
  "sigma": {"value": 0.5473565456500411, "unit": "normalized[0,1]", "status": "real"},
  "phi_nats": 8.878521735832347,
  "phi_normalized": 0.59190144905549,
  "psi_value": 0.5550399086090586,
  "sigma_value": 0.5473565456500411,
  "sinthoma_value": 0.6675341483873186,
  "provenance": {
    "path": "/tmp/omnimind/run/integration-loop/federation/dodecatiad_live.json",
    "format": "json",
    "sha256": "ed1589f1f9dc9b78c91b490784066a2732e0804a8ed90d077f721f4b4fd008e9",
    "bytes": 17942,
    "timestamp_utc": "2026-12-12T14:11:16.986917Z",
    "canonical_source": "omnimind-integration-loop-service",
    "machine": "9f75c1cff230",
    "writer_id": "omnimind-integration-loop-service",
    "writers": ["omnimind-integration-loop-service"],
    "cycle": 1510,
    "env_var": "OMNI_DODECATIAD_LIVE",
    "env_value": "/tmp/omnimind/run/integration-loop/federation/dodecatiad_live.json",
    "read_at": 1797084676.98,
    "reader": "omnimind-workspace-service::ingest_dodecatiad_live"
  },
  "feature_spec": ["house_value_scaled", "federation_cycle_frac", "phi_iit_normalized",
                   "psi", "sigma", "omega", "house_index_frac", "presence"]
}
```

Observações de contrato:

- `writer_id` no mapa **live** de metadados é o writer da federação; no estado
  **histórico** (`ModuleState`) o workspace estampa `writer_id`/`producer` com
  `omnimind-workspace-service` (regra do `write_module_state`). Por isso existe
  também `dodecatiad_writer_id`, sem colisão.
- Φ/Ψ/σ só aparecem com `status: "real"` quando o documento os traz; senão são
  `null` + `status: "absent"` (nunca zero inventado).

## 5. Persistência

### 5.1 `state.sqlite`

Colunas novas (criadas no schema e migradas por `ALTER TABLE` em DBs antigos):

| tabela | coluna | conteúdo |
|---|---|---|
| `service_metrics` | `dodecatiad_cycle` | ciclo da federação lido no tick |
| `service_metrics` | `dodecatiad_houses` | casas publicadas (0 em degradação) |
| `service_metrics` | `dodecatiad_status` | `real` ou `degraded` |
| `workspace_snapshots` | `dodecatiad_json` | documento `domain.dodecatiad` completo |

O `text_value` de `service_metrics` também carrega o bloco `dodecatiad`. A
invariante "1 linha por tick" é preservada (nenhuma linha extra é criada).

Consulta de auditoria:

```sql
SELECT cycle, dodecatiad_cycle, dodecatiad_houses, dodecatiad_status
FROM service_metrics ORDER BY ts;

SELECT cycle, modules, json_extract(dodecatiad_json, '$.cycle'),
       json_extract(dodecatiad_json, '$.houses_count'),
       json_extract(dodecatiad_json, '$.origin.sha256')
FROM workspace_snapshots ORDER BY cycle;
```

### 5.2 `metrics.json` → `domain.dodecatiad`

```json
{
  "status": "real",
  "reason": null,
  "cycle": 1510,
  "houses_count": 12,
  "expected_houses": 12,
  "houses": {"phi": 8.878521735832347, "psi": 0.5550399086090586, "...": 0.0},
  "missing_houses": [],
  "modules": ["dodeca.phi", "dodeca.psi", "..."],
  "modules_written": 12,
  "phi": {"nats": 8.878521735832347, "normalized": 0.59190144905549, "unit": "nats", "status": "proxy", "provenance": "energy_continuity_proxy_not_iit"},
  "psi": {"value": 0.5550399086090586, "unit": "normalized[0,1]", "status": "real"},
  "sigma": {"value": 0.5473565456500411, "unit": "normalized[0,1]", "status": "real"},
  "omega": 0.75,
  "epsilon": 0.37346859615011035,
  "sinthoma": {"house": "malkuth", "value": 0.6675341483873186, "published": false, "reason": "13ª casa (Sinthoma) — informativa, não é uma das 12 casas"},
  "federation": {"coherence_full": 1.0, "federation_state": "federated_multiplicity_operational",
                 "writer_count_active": 2, "writer_count_stale": 0, "writer_count_total": 2},
  "origin": {
    "path": "/tmp/omnimind/run/integration-loop/federation/dodecatiad_live.json",
    "format": "json",
    "sha256": "ed1589f1...",
    "bytes": 17942,
    "read_ok": true,
    "read_at": 1797084676.98,
    "timestamp_utc": "2026-12-12T14:11:16.986917Z",
    "canonical_source": "omnimind-integration-loop-service",
    "machine": "9f75c1cff230",
    "writer_id": "omnimind-integration-loop-service",
    "writers": ["omnimind-integration-loop-service"],
    "env_var": "OMNI_DODECATIAD_LIVE",
    "env_value": "..."
  },
  "units": {"houses_count": "count", "cycle": "count", "phi.nats": "nats", "...": "..."}
}
```

`--status` (somente leitura) expõe o último `dodecatiad_json` do DB em
`report["dodecatiad"]`; em DB antigo (coluna ausente) o campo é `null`.

## 6. Degradação explícita

| cenário | resultado |
|---|---|
| arquivo inexistente (JSON, irmão `.parquet` e lake) | `status:"degraded"`, `reason:"arquivo não existe: … (JSON, .parquet irmão e lake Parquet ausentes)"`, `houses_count:0`, `missing_houses` = 12, zero módulos |
| JSON inválido | `degraded`, `reason:"JSON inválido: …"`, zero módulos |
| ciclo ausente/não inteiro | `degraded`, `reason:"campo 'cycle' ausente ou não inteiro"` |
| casa ausente ou não finita | publica as demais; `degraded`, `missing_houses` nomeia a(s) casa(s); nenhum valor sintético |
| parte Parquet ilegível | `degraded`, `reason:"partição Parquet ilegível em …: …"` |
| lake Parquet vazio | `degraded`, `reason:"nenhuma partição .parquet em …"` |

Em todos os casos o tick continua `ok=true` (frame OMNIHOT1 publicado e
verificado); o ciclo geral vira `degraded` porque a fonte entrou em
`degraded_reasons` — a mesma regra dos outros produtores.

## 7. Testes

`crates/omnimind-workspace-core/tests/dodecatiad_workspace_ingestion.rs`
(7 testes; fixture com as 12 casas):

1. `fixture_12_houses_become_modules_db_rows_and_metrics` — 3 ciclos, 12
   módulos `dodeca.*` (e **não** `dodeca.malkuth`), metadados com
   machine/cycle/writer/provenance/Φ/Ψ/σ, `service_metrics`/`workspace_snapshots`,
   `domain.dodecatiad`, frame com as casas, `status_report`.
2. `absent_source_is_degraded_with_reason_and_no_invented_houses`.
3. `malformed_source_is_degraded_and_publishes_nothing`.
4. `partial_source_publishes_present_houses_and_names_the_missing_one`
   (11/12, `gamma` ausente).
5. `new_snapshot_cycle_replaces_module_state` (ciclo 710 → 711, Ψ 0.611 → 0.222).
6. `parquet_lake_is_read_when_json_is_missing` — parte Parquet real escrita por
   `ParquetVectorStore::write_parquet`, lida de volta (formato `parquet`,
   SHA-256 da parte); env apontando para o diretório do lake também funciona.
7. `parquet_only_request_degrades_with_explicit_reason` — `.parquet` corrompido
   → `degraded` com motivo que cita Parquet.

```bash
export CARGO_TARGET_DIR=/tmp/omnimind/target-agent-f
cargo test -p omnimind-workspace-core --test dodecatiad_workspace_ingestion   # 7 passed
cargo test -p omnimind-workspace-core -p omnimind-shm                          # 56 passed, 0 failed
cargo build -p omnimind-workspace-core --release
```

## 8. Smoke real (3 ciclos, 2026-12-12)

### A) fonte JSON (espelho canônico)

```bash
OMNI_DODECATIAD_LIVE=/tmp/omnimind/run/integration-loop/federation/dodecatiad_live.json \
  /tmp/omnimind/target-agent-f/release/omnimind-workspace-service \
  --ticks 3 --interval-ms 400 \
  --state-dir /tmp/omnimind/run/workspace-agent-f \
  --shm-path /tmp/omnimind/shm-agent-f.bin
```

```
cycle=1 ok=true modules=14 history=14 frame=40684B verify=true
cycle=2 ok=true modules=14 history=28 frame=59299B verify=true
cycle=3 ok=true modules=14 history=42 phi=8.929540 psi=0.437016 frame=79860B verify=true
done status=completed cycles=3 ok=3 failed=0
```

Resultado persistido:

```
metrics.domain.dodecatiad: status=real cycle=1501 houses_count=12 modules_written=12
origin: format=json sha256=ed1589f1f9dc9b78c91b490784066a2732e0804a8ed90d077f721f4b4fd008e9
        bytes=17942 machine=9f75c1cff230 writer_id=omnimind-integration-loop-service
        timestamp_utc=2026-12-12T14:11:16.986917Z read_ok=true
phi.nats=8.878521735832347 psi=0.5550399086090586 sigma=0.5473565456500411
domain.modules=14 (host_signal + workspace_state + 12 casas)
DB service_metrics: (1,1500,12,real) (2,1501,12,real) (3,1501,12,real)
DB workspace_snapshots: 3 linhas, modules=14, frame_verified=1, dodecatiad_json presente
```

### B) fonte Parquet (lake do loop, JSON ausente do caminho)

```bash
OMNI_DODECATIAD_LIVE=/tmp/omnimind/run/integration-loop/federation/parquet/dodecatiad_live \
  /tmp/omnimind/target-agent-f/release/omnimind-workspace-service \
  --ticks 3 --interval-ms 400 \
  --state-dir /tmp/omnimind/run/workspace-agent-f-pq \
  --shm-path /tmp/omnimind/shm-agent-f-pq.bin
```

```
cycle=1 ok=true modules=14 history=14 frame=39788B verify=true
cycle=2 ok=true modules=14 history=28 frame=60307B verify=true
cycle=3 ok=true modules=14 history=42 phi=8.928883 psi=0.437801 frame=79651B verify=true
done status=completed cycles=3 ok=3 failed=0
```

Resultado persistido:

```
metrics.domain.dodecatiad: status=real cycle=3 houses_count=12 modules_written=12
origin: format=parquet
        path=.../dt=2026-12-12/part-1797084467178-265843-0002.parquet
        sha256=758e907bb5087eaef601318c49cfc9881ecd4195449f46c094e8c471b06c6826
        bytes=83073 machine=9f75c1cff230 writer_id=omnimind-integration-loop-service
        timestamp_utc=2026-12-12T14:07:47.178134Z read_ok=true
phi.nats=6.125659771841366 psi=0.6038007984414165 sigma=0.32947145402971206
DB service_metrics: (1,3,12,real) (2,3,12,real) (3,3,12,real)
```

### C) fonte ausente (degradação honesta, binário real)

```bash
OMNI_DODECATIAD_LIVE=/tmp/omnimind/run/agent-f-nonexistent/dodecatiad_live.json \
  ... --once --state-dir /tmp/omnimind/run/workspace-agent-f-absent
```

```
cycle=1 ok=true modules=2 status=degraded (sem casas)
domain.dodecatiad: status=degraded cycle=null houses_count=0 modules=[]
reason: arquivo não existe: /tmp/omnimind/run/agent-f-nonexistent/dodecatiad_live.json
        (JSON, .parquet irmão e lake Parquet ausentes)
origin.read_ok=false; workspace modules dodeca.* = []
```

## 9. Limites conhecidos (honestos)

- **Frescor do Parquet é do loop**: no smoke B a parte mais nova tinha
  `cycle=3`/`ts=14:07:47` enquanto o JSON ao lado já estava em `cycle≈1510`.
  O workspace lê a parte mais nova e reporta exatamente o ciclo dela; não
  "promove" o Parquet a mais novo do que é. Quando o JSON existe, ele é o
  canônico (é o espelho que o loop reescreve a cada ciclo).
- **JSON inválido não cai para Parquet**: preferimos `degraded` com motivo a
  mascarar corrupção da fonte canônica.
- **Sem Qdrant, sem baseline do i5**: só estado desta máquina.
- Fora de escopo desta entrega: malha 464D, 104D, `/proc/omnimind`.

## 10. Arquivos

| arquivo | mudança |
|---|---|
| `crates/omnimind-workspace-core/src/service.rs` | ingestão JSON/Parquet, 12 módulos, migração SQLite, `domain.dodecatiad`, `--status` |
| `crates/omnimind-workspace-core/tests/dodecatiad_workspace_ingestion.rs` | 7 testes (fixture 12 casas + Parquet real + degradação) |
| `crates/omnimind-workspace-core/tests/workspace_service.rs` | `ServiceConfig` ganhou `dodecatiad_live_path` (fixture aponta para ausente) |
| `docs/RUNTIME_DODECATIAD_WORKSPACE.md` | este documento |

Sem commit/push (regra do operador).
