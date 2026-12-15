# Vetor interno `z_464` publicado por ciclo (`omnimind-mesh`)

O crate `omnimind-mesh` sempre compôs `z_t` (464 = 368 clínicos + 96
regulatórios) em cada ciclo, mas até aqui persistia apenas agregados
(`mesh_cycles`, normas por bloco em `blocks_json`, `metrics.json`). O
workspace, sem o vetor, publicava `mesh.464d` com o representante derivado das
normas (`is_mesh_internal_z=false`, `status=degraded`).

Este documento descreve o contrato novo: **o vetor interno é publicado por
ciclo**, sem representante, sem amostragem e sem inventar valor.

## 1. Superfícies de publicação (as quatro, no mesmo ciclo)

| superfície | caminho/chave | conteúdo |
|---|---|---|
| JSON atômico | `<state-dir>/mesh_z_464.json` | documento completo do ciclo (abaixo) |
| SQLite | `mesh_vectors` (1 linha/ciclo) + `mesh_cycles.vector_sha256`/`vector_path` | `vector_json` (464 f64), `sha256`, `payload_sha256`, normas por bloco, contratos, `machine_id`, `artifact_path` |
| Parquet | `parquet/mesh_cycles/dt=YYYY-MM-DD/run=<run_id>/part-<cycle>.parquet` | coluna `vector` `fixed_size_list<float64, 464>` (schema `omnimind-mesh-cycle/v2`) |
| `metrics.json` | `domain.vector` | `path`, `sha256.vector`/`payload`/`blocks`, `cycle`/`cycle_id`, normas, blocos, contratos, `published` |

`--status` expõe o mesmo conteúdo em modo somente leitura (`vector.*`) e
`--vector-sha <arquivo>` recalcula o SHA-256 de um artefato sem escrever nada.

## 2. Documento `mesh_z_464.json`

```json
{
  "schema": "omnimind-mesh-vector/v1",
  "service": "omnimind-mesh-service",
  "dim": 464, "clinical_dim": 368, "regulatory_dim": 96, "blocks": 15,
  "cycle": 3,
  "cycle_id": 3,
  "run_id": "mesh-18f08ea095e08c00-80d0c",
  "ts": 1797093072.4326465,
  "published_at": 1797093072.4941072,
  "machine_id": "omnimind-machine-v1:2a07fc857d19df8277d98f9c24067ae2",
  "machine_id_source": "local_stable_dmi",
  "operator": "C",
  "vector": [0.09413081363276969, "... 464 valores ..."],
  "vector_f64_le_hex": "ee23... 464×16 dígitos hex ...",
  "block_norms": { "freud": 0.5313, "...": "...", "social_validation": 2.9904 },
  "norms": { "l2": 8.047800841479473, "clinical": 6.661983778795983, "regulatory": 4.514982892013766 },
  "contracts": { "res_N2": 0.0, "res_RC": 0.0, "w_orth": 4.66e-15, "norm_ratio": 0.9999999999998764,
                 "n2_dev": 0.0, "r2_dev": 0.0, "c_fixed_point": 0.0, "c_lipschitz": 0.7, "ok": true },
  "sha256": { "vector": "cf7a4dfa...", "payload": "894445d4...", "blocks": "218d39a5..." },
  "bytes": { "vector_f64_le": 3712, "vector_json": 7864 },
  "surfaces": { "json": "mesh_z_464.json", "sqlite": "mesh_vectors.vector_json",
                "parquet": "mesh_cycles.vector (fixed_size_list<f64,464>)", "metrics": "domain.vector" },
  "semantics": "z_t interno composto por StructuredState::compose ...",
  "provenance": { "state_source": "structured_kilombo", "operator": "C", "anchor": "none ..." }
}
```

- `cycle` é o ciclo **do run** (1-based, o mesmo de `mesh_cycles.cycle`);
  `cycle_id` é o `mesh_cycles.id` global (monotônico entre runs). O workspace
  compara `cycle` com o ciclo da última linha de `mesh_cycles` — é isso que
  evita publicar artefato stale.
- `vector` é o `z_t` do ciclo, produzido por
  `StructuredState::compose(alpha)` sobre o estado que o operador INRC
  (`R,N,C,I` em rotação) evoluiu a partir da telemetria real da máquina. Não há
  amostragem, baseline, banco externo nem preenchimento artificial.
- `block_norms` são as 15 normas L2 na ordem canônica do kilombo, calculadas do
  mesmo `z` (idênticas ao `blocks_json` de `mesh_cycles`).
- `vector_f64_le_hex` é a imagem exata do vetor (`f64::to_le_bytes`, 7424
  dígitos). Serve para verificar `sha256.vector` byte a byte sem depender do
  parser de f64 (ver §4).
- Escrita atômica: `.tmp` + `fsync` + `rename` + `fsync` do diretório. Se a
  publicação falhar, o ciclo é marcado `degraded` no SQLite (`degrade_cycle`) e
  `domain.vector.published=false` com o motivo — banco e métricas concordam.

## 3. Identidades SHA-256

| campo | bytes hasheados |
|---|---|
| `sha256.vector` | `"omnimind-mesh-464d/vector/v1\0"` + 464×f64 LE |
| `sha256.payload` | `"omnimind-mesh-464d/payload/v1\0"` + `cycle` (u64 LE) + 464×f64 LE |
| `sha256.blocks` | `"omnimind-mesh-blocks/v1\0"` + JSON canônico das 15 normas |

Os dois primeiros prefixos são **os mesmos** do `omnimind-workspace-core`
(`mesh_vector_sha256`/`mesh_payload_sha256`): o workspace recalcula o hash do
artefato e o resultado tem de bater byte a byte com o publicado aqui. Os testes
`tests/vector_artifact.rs` recalculam com `sha2` e o prefixo literal,
independentemente do código do crate.

O crate habilita `serde_json` com `float_roundtrip` (parse de f64 com
arredondamento exato). Sem isso, `serde_json` pode ler 1 ULP diferente do valor
gravado — o que muda o SHA-256 do vetor. Ver §6.

## 4. SQLite

Migrações idempotentes (`ALTER TABLE ... ADD COLUMN` quando falta):

```sql
CREATE TABLE mesh_vectors (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    cycle_id INTEGER NOT NULL,        -- mesh_cycles.id
    run_id TEXT NOT NULL,
    cycle INTEGER NOT NULL,
    ts REAL NOT NULL,
    dim INTEGER NOT NULL,             -- 464
    vector_json TEXT NOT NULL,        -- array JSON dos 464 f64
    sha256 TEXT NOT NULL,             -- sha256.vector
    payload_sha256 TEXT NOT NULL,     -- sha256(cycle + vetor)
    blocks_json TEXT NOT NULL,        -- 15 normas
    contracts_json TEXT NOT NULL,     -- contratos do ciclo
    artifact_path TEXT NOT NULL,
    machine_id TEXT NOT NULL,
    UNIQUE(run_id, cycle)
);
-- mesh_cycles ganhou: vector_sha256 TEXT, vector_path TEXT
```

`mesh_cycles` e `mesh_vectors` são gravados **na mesma transação**
(`store::insert_cycle`), que devolve `mesh_cycles.id`; `mesh_vectors.cycle_id`
é esse id. Leitura: `store::latest_vector` / `store::vector_for_cycle`, com
`StoredVector::sha_matches()` recalculando o sha do `vector_json` gravado.

## 5. Parquet

- Schema `omnimind-mesh-cycle/v2`: 41 campos; o novo é
  `vector: fixed_size_list<item: float64, 464>` (nullable), antes de
  `schema_version`.
- Partições v1 (40 campos, sem vetor) continuam legíveis: `read_rows` aceita
  os dois schemas e devolve `CycleRecord.vector = None` para v1.
- `CycleRecord` ganhou `vector`, `vector_sha256`, `vector_path`; ao ler uma
  partição o `vector_sha256` é recalculado do vetor lido (auditoria
  independente do banco).
- `examples/lake_dump` imprime `vector_dim` e `vector_sha256` por linha.

## 6. Consumidor: `mesh.464d` no workspace

O contrato de arquivos não mudou (o crate continua sem dependentes): o
workspace procura `OMNI_MESH_VECTOR`, senão `<mesh_dir>/mesh_z_464.json`. Com o
artefato presente, do ciclo corrente e com 464 valores finitos, ele passa a
publicar:

```
vector_source       = mesh_published_z_464
is_mesh_internal_z  = true
status              = real
norms.reconstructed.block_norms_max_abs_residual = 0.0
norms.reconstructed.norm_s_abs_delta             = 0.0
```

Não há mais o representante `mesh_cycles_block_norm_expansion` no caminho
normal; ele permanece apenas como fallback documentado quando o artefato está
ausente/stale (bancos antigos, publicação falha).

### Nota de parser (1 ULP)

`sha256.vector` identifica os f64 exatos. Um consumidor que leia o JSON com
`serde_json` **sem** `float_roundtrip` pode obter 1 ULP de diferença em alguns
valores e, portanto, outro SHA-256 (os valores e as normas continuam iguais a
~1e-15). Medido nesta VM, os dois builds do workspace lendo **o mesmo**
artefato do ciclo 3 (`mesh-vector-final`, `sha256.vector =
cf7a4dfa…cc5`):

| build do workspace | `sha256.vector` do módulo | residual por bloco |
|---|---|---|
| com `float_roundtrip` (build que inclui `omnimind-mesh` no grafo) | `cf7a4dfa12924577cabf89827ab8c5d06d39193b748c75dcf335675579b42cc5` (igual ao artefato) | `0.0` |
| `cargo build -p omnimind-workspace-core` isolado | `8741432ddab9f8a2209973e2d88a3142e8e94242636da0f73c864d95b24c3a44` | `1.11e-16` |

Correção do lado do consumidor (uma linha no `Cargo.toml` do workspace, fora do
escopo deste crate): `serde_json = { version = "1.0", features =
["float_roundtrip"] }`. Enquanto isso, `vector_f64_le_hex` permite conferir os
bytes exatos sem depender do parser.

## 7. Testes

`cargo test -p omnimind-mesh` (79 testes):

- `src/vector.rs` (6 unitários): 464 valores finitos, 15 normas, rejeição de
  463/NaN/bloco faltando, round-trip documento↔payload com hashes, detecção de
  vetor adulterado, identidade de máquina estável.
- `tests/vector_artifact.rs` (6): artefato real do ciclo (464, clínico e
  regulatório não nulos, 15 normas, contratos fechados, hashes recalculados com
  prefixo literal do workspace, coerência com `mesh_cycles`/`mesh_vectors`,
  `domain.vector`); round-trip JSON↔SQLite↔Parquet bit-exato; SHA-256 estável
  em reinício de processo (`--once` duas vezes + `--vector-sha` em processo
  separado, ciclo do run 1 ainda verifica); contrato de leitura do workspace
  (ciclo corrente ⇒ `is_mesh_internal_z=true`); `--status` somente leitura;
  validação de payload.
- `tests/parquet_roundtrip.rs`: schema v2 de 41 campos com
  `fixed_size_list<f64,464>`, round-trip bit-exato do vetor, v1 legível sem
  vetor, vetor nulo preservado como ausente.
- `tests/service_smoke.rs`, `persistence_status.rs`, `sigterm_shutdown.rs`,
  `anchor_local.rs`, `structure_kilombo.rs`, `algebra_parity.rs`,
  `projection_464_64.rs`: inalterados e verdes.

## 8. Evidência executada (2026-12-12, VM L4, GPU L4)

`CARGO_TARGET_DIR=/tmp/omnimind/target-agent-n`.

```
cargo build --release -p omnimind-mesh --bin omnimind-mesh-service   → exit 0 (build=d577ee525cf7)
cargo test -p omnimind-mesh                                          → 79 passed, 0 failed
cargo test --release -p omnimind-mesh                                → 79 passed, 0 failed
```

Smoke real de 3 ciclos (state dir isolado, release):

```
$ omnimind-mesh-service --ticks 3 --interval-ms 300 --state-dir /tmp/omnimind/run/mesh-vector-final
vetor z_464: /tmp/omnimind/run/mesh-vector-final/mesh_z_464.json (machine_id=omnimind-machine-v1:2a07fc857d19df8277d98f9c24067ae2 source=local_stable_dmi)
cycle=1 status=operational norm_s=4.504260 res_N2=0.000e0 res_RC=0.000e0 w_orth=4.663e-15 parquet_ok=true vector_ok=true z464_sha=fd7a84df1b29d92d1b6d03dfb997b4aa59d949007113d3f3cf33e6a4c0076736 dur_ms=55.5
cycle=2 status=operational norm_s=9.028185 res_N2=0.000e0 res_RC=0.000e0 w_orth=4.663e-15 parquet_ok=true vector_ok=true z464_sha=017ad409108c85d08cdaf482b24cdb84921116e5c755f9c0738b8e794befa136 dur_ms=61.7
cycle=3 status=operational norm_s=8.047801 res_N2=0.000e0 res_RC=0.000e0 w_orth=4.663e-15 parquet_ok=true vector_ok=true z464_sha=cf7a4dfa12924577cabf89827ab8c5d06d39193b748c75dcf335675579b42cc5 dur_ms=61.1
run=mesh-18f08ea095e08c00-80d0c encerrado status=operational ciclos=3 ok=3 falhas=0
```

Artefato do ciclo 3 (19 854 B):

```
schema=omnimind-mesh-vector/v1  cycle=3  cycle_id=3  dim=464 (368+96)  blocks=15
run_id=mesh-18f08ea095e08c00-80d0c  operator=C  machine_id=omnimind-machine-v1:2a07fc857d19df8277d98f9c24067ae2
vector: 464 valores, 392 não nulos, first3=[0.09413081363276969, 0.11002120720162578, 0.07269837461313931]
norms: l2=8.047800841479473 clinical=6.661983778795983 regulatory=4.514982892013766
sha256.vector  = cf7a4dfa12924577cabf89827ab8c5d06d39193b748c75dcf335675579b42cc5
sha256.payload = 894445d45d103bc2f090c9459f54a7f57ce7e13468c4c7fe8d7c6b2d1da64b88
sha256.blocks  = 218d39a53e524a7911ac47ce98706cd2d854b487f4f379b033ace02f8d029b06
contracts: res_N2=0 res_RC=0 w_orth=4.66e-15 n2_dev=0 r2_dev=0 c_fixed=0 lip=0.7 ok=true
```

SQLite (`--status`, somente leitura):

```
counts = {service_runs:1, service_metrics:96, mesh_cycles:3, mesh_vectors:3, service_state:8}
vector = {published:true, cycle:3, cycle_id:3, dim:464, blocks:15,
          sha256.artifact = sha256.db = cf7a4dfa…cc5,
          artifact_self_verified:true, db_matches_artifact:true,
          cycles:{db_last:3, artifact:3, artifact_matches_db:true},
          db_sha_matches_vector:true, contracts_ok:true}
mtime de state.sqlite e mesh_z_464.json inalterados; nenhum -wal/-shm criado.
```

Parquet (`lake_dump`, leitura do vetor da partição):

```
cycle=3 … vector_dim=464 vector_sha256=cf7a4dfa12924577cabf89827ab8c5d06d39193b748c75dcf335675579b42cc5
```

Workspace real lendo o artefato (`--ticks 3`, state dir/shm isolados):

```
cycle=1..3 ok=true status=operational modules=15 frame≈89 KB verify=true   → exit 0
domain.mesh_464d = {cycle:3, status:"real", vector_source:"mesh_published_z_464",
                    is_mesh_internal_z:true, dim:464, embedding_dim:256,
                    sha256.vector:"cf7a4dfa…cc5" (= artefato),
                    norms.reconstructed.block_norms_max_abs_residual:0.0,
                    norms.reconstructed.norm_s_abs_delta:0.0,
                    projection.output_l2_norm:6.095040443613852,
                    machine_id:"omnimind-machine-v1:2a07fc857d19df8277d98f9c24067ae2",
                    notes:[], reason:null}
```

## 9. Operação

```bash
# build + testes
CARGO_TARGET_DIR=/tmp/omnimind/target-agent-n cargo build --release -p omnimind-mesh --bin omnimind-mesh-service
CARGO_TARGET_DIR=/tmp/omnimind/target-agent-n cargo test -p omnimind-mesh

# publicar no state dir do runtime
omnimind-mesh-service --ticks 0 --interval-ms 1000 --state-dir /tmp/omnimind/run/mesh

# auditar
omnimind-mesh-service --status --state-dir /tmp/omnimind/run/mesh
omnimind-mesh-service --vector-sha /tmp/omnimind/run/mesh/mesh_z_464.json
lake_dump /tmp/omnimind/run/mesh
```

`OMNI_MACHINE_ID` sobrepõe a identidade de hardware (senão DMI + CPU + kernel +
RAM, mesmo algoritmo do workspace).

## 10. Fronteiras

- Dono: `crates/omnimind-mesh` (src, testes, exemplos e estes docs). Nenhum
  outro crate foi editado; `Cargo.toml` raiz e `runtime/manifest.yaml`
  intocados.
- Dependência nova: `sha2 = "0.10"` (já no `Cargo.lock` do workspace) e a
  feature `float_roundtrip` do `serde_json`.
- Sem commit/push.
