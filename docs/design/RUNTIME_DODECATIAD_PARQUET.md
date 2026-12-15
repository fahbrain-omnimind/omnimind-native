# Parquet da Dodecatíade no IntegrationLoop (runtime nativo)

Status: **implementado** em `crates/omnimind-integration-loop/src/federation.rs`
(escrita) com testes em `crates/omnimind-integration-loop/tests/federation_parquet_tests.rs`.

Este documento descreve o caminho **nativo** de persistência da federação
Dodecatíade: uma partição Parquet por ciclo, escrita com `arrow`/`parquet` e
relida por `read_live_cache_parquet_first`. **Qdrant não é caminho nativo** e
nunca é requisito (`FederationConfig::qdrant_url = None` no serviço).

## 1. Regra respeitada: cada máquina tem seu banco

A Dodecatíade lê esta máquina (`/proc`, `nvidia-smi`, cgroup, RAPL, thermal) e
grava o estado **desta** máquina. Toda part leva `provenance="machine"`;
nenhum baseline de Dodecatíade do i5 é importado. `writer_id` e `build` (SHA
curto do binário) identificam quem escreveu.

## 2. Layout (append-only, `dt=`)

```
<state_dir>/federation/parquet/dodecatiad_live/
  dt=YYYY-MM-DD/
    part-<epoch_ms>-<pid>-<seq>.parquet      # 1 partição = 1 ciclo
```

No serviço, `state_dir` é `--state-dir` (ex.: `$OMNIMIND_RUN_ROOT/integration-loop`),
portanto o lake vivo fica em:

```
$OMNIMIND_RUN_ROOT/integration-loop/federation/parquet/dodecatiad_live/dt=YYYY-MM-DD/part-*.parquet
```

Cada part é escrita em arquivo irmão `.<nome>.parquet.tmp` e **renomeada**
para o nome final (`fs::rename`), de modo que leitores nunca observam part
truncada. Compressão **ZSTD**. Uma part tem exatamente **1 linha** (o ciclo).

## 3. Schema estável (`schema_version = "2"`, compatível com v1)

*(Nota atual: `crates/omnimind-integration-loop/src/federation.rs` evoluiu o
schema para `schema_version = "2"` adicionando a coluna `machine_id` (Utf8);
partições v1 antigas continuam legíveis com fallback `"unknown"`.)*

Ordem das colunas é estável; `phi/psi/sigma/epsilon/phi_operational_support`
são `Float64` **nuláveis** ("quando houver"). `provenance` é sempre `machine`.

| coluna | tipo Arrow | nulo? | semântica |
|---|---|---|---|
| `schema_version` | Utf8 | não | versão do schema (`"2"` no runtime atual; `"1"` nas partições legadas) |
| `cycle` | Int64 | não | número do ciclo do IntegrationLoop |
| `ts` | Utf8 | não | timestamp ISO-8601 UTC (micros) do snapshot |
| `ts_epoch` | Float64 | não | mesmo instante em epoch seconds |
| `houses_json` | Utf8 | não | casas da Dodecatíade (JSON object) |
| `houses_count` | Int64 | não | nº de casas no objeto |
| `phi` | Float64 | **sim** | Φ quando houver |
| `psi` | Float64 | **sim** | Ψ quando houver |
| `sigma` | Float64 | **sim** | σ quando houver |
| `epsilon` | Float64 | **sim** | ε quando houver |
| `phi_operational_support` | Float64 | **sim** | Φ MaxEnt normalizado |
| `writer_id` | Utf8 | não | writer que produziu o snapshot |
| `writer_role` | Utf8 | não | papel inferido (`canonical_sovereign_writer`, ...) |
| `canonical_source` | Utf8 | não | writer eleito canônico na federação |
| `canonical` | Boolean | não | `writer_id == canonical_source` |
| `writer_count` | Int64 | não | nº de writers no documento federado |
| `status` | Utf8 | não | status do snapshot (`sovereign_soma_active`, ...) |
| `build` | Utf8 | não | SHA curto do binário (`OMNIMIND_BUILD_SHA`) |
| `provenance` | Utf8 | não | sempre `machine` |
| `id` | Utf8 | não | `dodecatiad:<cycle>:<writer_id>` |
| `vector` | FixedSizeList&lt;Float32, 12&gt; | não | 12 casas em ordem fixa (compat. vector store) |
| `payload` | Utf8 | não | linha completa + casas decodificadas (JSON) |
| `domain` | Utf8 | não | `dodecatiad` |
| `collection` | Utf8 | não | `dodecatiad_live` |
| `text` | Utf8 | sim | reservado (não usado) |

O vetor de 12 dims usa ordem fixa
`phi, psi, sigma, epsilon, lambda, omega, gamma, zeta, aleph, maat, axiom, kether`
(`DODECATIAD_PARQUET_VECTOR_HOUSES`). A fonte de verdade é `houses_json`; o
vetor só existe para o arquivo também ser legível por
`omnimind_vector::parquet_store::ParquetVectorStore` (colunas Neuro-Bio
`id/vector/payload/domain/collection/text`). Ausência/não-finito no vetor vira
`0.0` **apenas nessa coluna derivada** — nada é inventado em `houses_json`.

## 4. Escrita (por ciclo)

`FederatedSnapshotStore::write_live_snapshot` (chamado por
`IntegrationLoop::process_dodecatiad_sync`, uma vez por ciclo) executa:

1. elege o writer canônico (score da malha polifônica);
2. monta `FederationParquetRow::from_snapshot(...)` com as casas **deste**
   ciclo;
3. `write_federation_parquet_part(&self.config.parquet_dir, &row)` →
   `<dir>/dt=YYYY-MM-DD/part-*.parquet` (ZSTD, `.tmp` + `rename`);
4. grava no documento federado o bloco `parquet` com `status`, `path`,
   `collection`, `schema_version`, `rows_written`, `provenance`,
   `qdrant_required: false`; em falha, `status="degraded"` e `reason`
   (fail-open: JSON/JSONL/SQLite continuam canônicos).

APIs públicas relevantes:

```rust
use omnimind_integration_loop::federation::{
    federation_parquet_files, federation_parquet_schema, read_federation_parquet_rows,
    write_federation_parquet_part, FederationParquetRow, FederatedSnapshotStore,
    FEDERATION_PARQUET_COLLECTION, FEDERATION_PARQUET_PROVENANCE,
    FEDERATION_PARQUET_SCHEMA_VERSION, FEDERATION_PARQUET_VECTOR_DIM,
};

// escrita direta de uma linha
let row = FederationParquetRow::from_snapshot(&snap, cycle, &canonical, &houses, 1, None);
let path = write_federation_parquet_part(&lake_dir, &row)?;

// leitura de volta
let rows = read_federation_parquet_rows(&lake_dir)?;         // Vec<FederationParquetRow>
let store = store.read_live_cache_parquet_first();           // Option<ParquetVectorStore>
let last  = store.read_last_live_parquet_row();              // Option<FederationParquetRow>
```

Dependências: `arrow = "53"` e `parquet = "53"` no `Cargo.toml` **do crate**
(mesmas versões já usadas por `omnimind-vector`; sem novas crates na árvore).

## 5. Leitura (`read_live_cache_parquet_first`)

Ordem de tentativa, todas locais, sem Qdrant:

1. `ParquetVectorStore::load_partitioned_dir(<parquet_dir>, Some("dodecatiad_live"))`
   — layout `ParquetTable` (`<dir>/<collection>/dt=*/part-*.parquet`);
2. `load_partitioned_dir(<parquet_dir>, None)` — todas as coleções;
3. `load_directory(<parquet_dir>)` — `.parquet` soltos na raiz;
4. **layout nativo da federação** (`<dir>/dt=*/part-*.parquet`): lido por
   `read_federation_parquet_rows` e convertido em `ParquetVectorStore`
   (`federation_rows_to_store`). As partes carregam as colunas Neuro-Bio, então
   o mesmo arquivo serve o lake e o live-cache.

Sem parts legíveis → `None` (nunca "inventa" estado a partir do JSON).

## 6. Degradação explícita

- Se a escrita falhar (path read-only, arquivo no lugar do diretório, etc.), o
  documento federado registra:

```json
"parquet": {"status": "degraded", "reason": "...", "rows_written": 0, "qdrant_required": false}
```

- `degraded` com motivo é o resultado correto — não há fallback silencioso nem
  escrita em Qdrant.
- `read_live_cache_parquet_first()` devolve `None` quando não há part legível.

## 7. Testes

```bash
export CARGO_TARGET_DIR=target
cargo test -p omnimind-integration-loop --test federation_parquet_tests
cargo test -p omnimind-integration-loop        # 99 testes preexistentes + novos
```

Cobertura nova (`tests/federation_parquet_tests.rs`, 6 testes + 1 smoke
`#[ignore]`):

- `three_cycles_write_three_parquet_parts_with_stable_schema` — 3 ciclos →
  ≥3 parts, schema persistido (nomes/tipos/nulidade), 1 linha por part,
  `provenance=machine`, `build`, `houses_json` round-trip;
- `read_live_cache_parquet_first_reads_back_federation_lake` — leitura de volta
  pelo `ParquetVectorStore` (3 registros, coleção correta, vetor 12D);
- `loop_writes_one_parquet_part_per_cycle_end_to_end` — `IntegrationLoop`
  rodando 3 ciclos reais grava 1 part por ciclo; doc `parquet.status=ok`;
- `parquet_write_failure_marks_degraded_with_reason` — falha de escrita gera
  `degraded` + motivo, JSON canônico íntegro, leitura → `None`;
- `qdrant_is_optional_and_never_required` — `qdrant_url=None` (default) e
  `qdrant_required=false`;
- `row_payload_roundtrips_through_json`.

Smoke sobre o state dir vivo:

```bash
cargo build --release -p omnimind-integration-loop
target/release/omnimind-integration-loop-service \
  --state-dir $OMNIMIND_RUN_ROOT/integration-loop --ticks 3 --interval-ms 250

OMNIMIND_FEDERATION_STATE_DIR=$OMNIMIND_RUN_ROOT/integration-loop \
  cargo test -p omnimind-integration-loop --test federation_parquet_tests \
  -- --ignored --nocapture read_back_live_state_dir
```

Evidência do smoke (3 ciclos, 2026-12-12):

```
lake_dir=$OMNIMIND_RUN_ROOT/integration-loop/federation/parquet/dodecatiad_live parts=3
part=.../dt=2026-12-12/part-1797084466626-265843-0000.parquet bytes=82097
part=.../dt=2026-12-12/part-1797084466904-265843-0001.parquet bytes=82847
part=.../dt=2026-12-12/part-1797084467178-265843-0002.parquet bytes=83073
rows_in_part=1
col=schema_version type=Utf8 nullable=false
col=cycle type=Int64 nullable=false
... (25 colunas conforme §3)
rows=3
cycle=1 ... phi=6.103983693384742 sigma=0.34490558120471554 writer_id=omnimind-integration-loop-service build=d577ee525cf7 provenance=machine
cycle=2 ... phi=6.114821732613055 psi=0.6040340267939851 ...
cycle=3 ... phi=6.125659771841366 epsilon=0.3016516809614542 ...
parquet_first_records=3
```

## 8. O que NÃO é

- Não é Qdrant: `maybe_dual_write_qdrant` só age se `qdrant_url` for `Some`;
  no serviço ele é `None`. Sem Qdrant o runtime é completo.
- Não é baseline de outra máquina: `provenance="machine"` em toda linha.
- Não é stub: escrita, schema, leitura de volta e degradação têm teste com
  arquivo real no disco.
