# P0 da federação — `machine_id`, Qdrant gateado, writers deduplicados

> **Escopo:** `crates/omnimind-integration-loop/src/federation.rs` e os testes
> do crate (`tests/federation_p0_tests.rs`, `tests/federation_parquet_tests.rs`).
> Nenhum outro crate, `Cargo.toml` raiz, DB de produção ou serviço em operação
> foi alterado; nenhum commit/push.
> **Fonte de verdade do porte:** `/content/omnimind-kilombo` (referência de
> código/operação). `omni_worker` não foi usado. Sem baseline do i5: cada
> máquina grava o próprio banco/Parquet.

## 1. P0 corrigidos

### 1.1 `machine_id` estável e persistente

Antes: a identidade de máquina era o **hostname do container** (workspace lia
`read_hostname()`), e o Parquet gravava só a constante
`provenance="machine"` sem dizer *qual* máquina. Hostname de container muda a
cada recriação, então "banco por máquina" era convenção de pasta.

Agora (`federation.rs:91-232`):

- `MachineIdentity { id, source, hostname, persisted_path }` — resolvida no
  `FederatedSnapshotStore::new` (`:1108`) e guardada em `store.machine`.
- Ordem de resolução, primeira que existir vence:
  1. `<federation_state_dir>/machine_id` — **autoridade persistida** (restart);
  2. `OMNIMIND_MACHINE_ID` — seed explícito do operador (persistido);
  3. `/etc/machine-id` (ou `/var/lib/dbus/machine-id`) + modelo de CPU +
     kernel, destilados por FNV-1a 128 → `mid-<32 hex>`;
  4. UUID v4 gerado e persistido (último recurso).
- `hostname` é gravado **apenas como informação**; nunca é a identidade.
- O arquivo é criado com `create_new` (primeiro writer vence), então dois
  processos que subam juntos convergem para o mesmo id.
- Gravação em todos os espelhos:
  - JSON canônico: `machine_id` (topo) + `machine{id,source,hostname,...}`
    (`:1279-1289`);
  - JSONL: cada linha é o documento, logo carrega `machine_id`;
  - SQLite `dodecatiad_snapshots.machine_id` com migração idempotente
    `ALTER TABLE ... ADD COLUMN` para bancos v1 (`:1093,1152-1161`);
  - Parquet: coluna obrigatória `machine_id` (schema v2, `:556,630,780,995`).

Observação de proveniência: `source` distingue `state_file`, `env`,
`etc_machine_id`, `generated`. Restore de banco de outra máquina pode ser
detectado comparando `machine_id` — a política de recusa/`--adopt` fica no
restore (`scripts/omnimind_backup_restore.py`), fora deste crate.

### 1.2 Qdrant nunca obrigatório; zeros proibidos

Antes: `maybe_dual_write_qdrant` existia no caminho de escrita e, se
`qdrant_url` fosse configurado, publicava `"vector": vec![0.0f32; 4]` — vetor
fabricado de 4 zeros para uma Dodecatíade de 12 casas.

Agora (`federation.rs:1442-1587`):

- Gate: o dual-write só existe com `OMNIMIND_ENABLE_QDRANT=1` (ou `true`).
  Desligado → documento traz
  `qdrant{"enabled":false,"status":"disabled","required":false}` e **nenhum
  socket é aberto** (o teste prova com `TcpListener`).
- Habilitado sem `qdrant_url` → `status:"error"` explícito; nada é enviado.
- Habilitado → vetor **real de 12 casas** derivado de `houses` (mesma ordem de
  `DODECATIAD_PARQUET_VECTOR_HOUSES`, `:560-568`).
- Vetor nulo/curto (casas ausentes ou todas zero) → `status:"error"` com
  motivo "vetor derivado nulo... proibido"; **nada é enviado** (abort, não
  fabrica dado).
- `parquet.qdrant_required` continua `false`; Qdrant é sempre opcional.

### 1.3 Writers/coerência deduplicados

Antes (`federation.rs` antigo, ~1031-1042): `candidates` era montado a partir
de `writers_map` (que **já continha** o writer deste ciclo) e depois recebia
`candidates.push(snap.clone())`. Um único writer real virava 2 amostras
idênticas → `writer_count_total=2`, `federation_state="federated_multiplicity_operational"`
e `coherence_full≈1.0` fabricada pela duplicata.

Agora (`federation.rs:1245-1305`):

- `by_id: HashMap<writer_id, WriterSnapshot>`: o snapshot do ciclo
  **substitui** a cópia anterior do mesmo `writer_id`; nunca soma.
- `candidates` é ordenado por `writer_id` (determinismo).
- Coerência calculada **uma vez** sobre os writers deduplicados; o Parquet
  grava `writer_count = pc.writer_count_total` (`:1312-1321`).
- Com 1 writer: `writer_count_total=1`, `writer_count_active=1`,
  `federation_state="single_thread_cohesion"`, `coherence_full=1.0` **pela
  regra de 1 writer** (em `omnimind-consciousness`, `total<=1`), não por
  duplicata.
- Com 2 writers distintos: `writer_count_total=2`; reaparecer o mesmo writer
  em ciclo posterior atualiza, não soma.

## 2. Schema Parquet v2

- `schema_version = "2"` (`:556`): adiciona `machine_id` (Utf8, não-nulo)
  depois de `build`.
- Parts v1 continuam legíveis: `row_from_batch` cai em `machine_id="unknown"`
  quando a coluna não existe (`:995`). Nada de reescrever part antiga.
- Uma partição por ciclo (`dt=YYYY-MM-DD/part-*.parquet`) mantida; colunas
  Neuro-Bio (`id/vector/payload/domain/collection/text`) mantidas para o
  `ParquetVectorStore`.
- `payload` (JSON) também carrega `machine_id` (via serde da linha).

## 3. Testes (novos/atualizados)

`tests/federation_p0_tests.rs`:

| Teste | Prova |
|---|---|
| `machine_id_is_stable_across_restart_and_written_everywhere` | id ≥16 chars, ≠ hostname; arquivo `machine_id`; JSON/JSONL/SQLite/Parquet com o mesmo id; novo `Store` no mesmo state dir → mesmo id |
| `machine_id_file_is_authoritative_not_hostname` | arquivo persistido vence (simula restore/backup) e espelha em JSON/SQLite/Parquet |
| `resolve_machine_identity_prefers_persisted_file_over_env_seed` | precedência arquivo > env |
| `qdrant_disabled_by_default_opens_no_socket` | 3 ciclos, `qdrant.status=disabled`, `TcpListener` não recebe conexão |
| `qdrant_enabled_aborts_on_zero_vector_and_sends_nothing` | `OMNIMIND_ENABLE_QDRANT=1` + casas vazias → `status=error`, motivo de zeros, socket sem conexão |
| `qdrant_enabled_posts_real_12_house_vector_when_configured` | `PUT /collections/dodecatiad/points`, `vector` com 12 dims não nulas, `payload.machine_id` |
| `single_writer_is_not_duplicated_across_cycles` | 3 ciclos: `writer_count_total=1`, `single_thread_cohesion`, coerência 1.0 por regra de 1 writer; Parquet `writer_count=1` |
| `two_distinct_writers_are_counted_exactly_once_each` | 2 writers → total 2; reaparecer não soma |
| `rewriting_the_same_snapshot_in_one_cycle_counts_once` | reenvio idêntico continua 1 |

`tests/federation_parquet_tests.rs` (existente): smoke ignorado
`read_back_live_state_dir` agora imprime/valida `machine_id` em cada linha.

## 4. Comandos e aceitação

```bash
cd /content/omnimind-native
export CARGO_TARGET_DIR=/tmp/omnimind/target-agent-h

cargo build --release -p omnimind-integration-loop --bin omnimind-integration-loop-service
cargo test -p omnimind-integration-loop
```

Smoke de 3 ciclos e verificação de `machine_id` no JSON + Parquet:

```bash
rm -rf /tmp/omnimind/run-agent-h
/tmp/omnimind/target-agent-h/release/omnimind-integration-loop-service \
  --ticks 3 --interval-ms 10 --state-dir /tmp/omnimind/run-agent-h
python3 - <<'PY'
import json
d=json.load(open('/tmp/omnimind/run-agent-h/federation/dodecatiad_live.json'))
print('machine_id=', d['machine_id'], 'machine=', d['machine'])
print('writers=', list(d['writers']), 'counts=', d['polyphonic_coherence'])
print('parquet=', d['parquet']['status'], 'qdrant=', d['qdrant'])
PY
OMNIMIND_FEDERATION_STATE_DIR=/tmp/omnimind/run-agent-h \
  cargo test -p omnimind-integration-loop --test federation_parquet_tests \
  -- --ignored --nocapture read_back_live_state_dir
```

Critérios:

1. `cargo test -p omnimind-integration-loop` exit 0 (lib + integração).
2. `cargo build --release ... --bin omnimind-integration-loop-service` exit 0.
3. Smoke 3 ciclos: `cycles_total=3`; `machine_id` igual em
   `dodecatiad_live.json`, `.jsonl`, `dodecatiad_live.sqlite` e nas 3 parts
   Parquet; `machine_id` ≠ hostname do container.
4. `polyphonic_coherence.writer_count_total=1` com um writer, estado
   `single_thread_cohesion`.
5. `qdrant.status=disabled` (sem `OMNIMIND_ENABLE_QDRANT=1`) e nenhum socket.

## 5. Limites

- `machine_id` é fingerprint (FNV-1a 128), **não** segredo criptográfico. A
  vault/criptografia de segurança é outro módulo.
- A política de recusa de DB de outra máquina no restore não foi implementada
  aqui (fora do crate); este P0 entrega a identidade persistida e auditável
  que torna a checagem possível.
- Não rodei dois containers concorrentes contra o mesmo state dir; o
  `create_new` garante primeiro-writer-vence por desenho, mas a corrida
  multi-host não é testável nesta VM.
