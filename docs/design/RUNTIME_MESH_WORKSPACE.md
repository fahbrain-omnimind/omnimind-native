# Runtime — malha 464D → `SharedWorkspace` (`mesh.464d`)

Acoplamento da malha psicanalítica nativa (`crates/omnimind-mesh`,
`omnimind-mesh-service`) ao workspace vivo (`crates/omnimind-workspace-core`,
`omnimind-workspace-service`), conforme [`RUNTIME_CONTRACT.md`](RUNTIME_CONTRACT.md)
e o mapa [`PSYCHOANALYTIC_NETWORK_MAP.md`](PSYCHOANALYTIC_NETWORK_MAP.md) §5
(“a malha 464D é uma ilha no grafo de crates”).

O crate `omnimind-mesh` **continua sem dependentes**: o acoplamento é por
**contrato de arquivos** (`state.sqlite` + `metrics.json` + artefato opcional
`z_464`), não por dependência de Cargo. Assim nenhum `Cargo.toml` de outro
crate é tocado e a malha permanece isolada como biblioteca/serviço.

## 1. Contrato de entrada

| Item | Valor |
|---|---|
| Env da DB | `OMNI_MESH_STATE` (vazio ⇒ default) |
| Default | `$OMNIMIND_RUN_ROOT/mesh/state.sqlite` |
| Fonte primária | tabela `mesh_cycles` (última linha por `id DESC`) |
| Fallback | `<dir>/metrics.json` do `omnimind-mesh-service` (`domain.*`) |
| Vetor 464D (opcional) | `OMNI_MESH_VECTOR` → JSON; senão `<mesh_dir>/mesh_z_464.json` ou `z_464.json` |
| Módulo publicado | `mesh.464d` (nome fixo) |
| Projeção | 464 → `embedding_dim` (default 256) determinística |

Leitura **somente-leitura**: `mode=ro` (WAL ativo) ou `immutable=1` (DB
fechado). O leitor nunca cria `-wal`/`-shm` e nunca escreve no banco da malha.

Artefato de vetor aceito:

*(Nota atual 2026-12-15: `omnimind-mesh` já publica `z_464` diretamente e o
`workspace/metrics.json` vivo reporta `status: "real"`, `vector_source: "mesh_published_z_464"`,
`is_mesh_internal_z: true`. O JSON abaixo ilustra o modo fallback histórico quando
apenas `blocks_json` está presente.)*

```json
{"cycle": 2356, "vector": [0.0, ...464 valores...]}
```

(`vector`, `z` ou `values`; um array direto de 464 também é aceito). Se o
`cycle` do artefato divergir do ciclo da DB, o artefato é **ignorado como
stale** e a nota `… — ignorado (stale)` vai para `domain.mesh_464d.notes`.

## 2. Vetor: o que é real, o que é derivado

Desde [`RUNTIME_MESH_VECTOR.md`](RUNTIME_MESH_VECTOR.md), `omnimind-mesh`
publica o **vetor interno `z_464` por ciclo** (`mesh_z_464.json` + tabela
`mesh_vectors` + coluna `vector` do Parquet + `domain.vector` no
`metrics.json`). O caminho normal do workspace é o vetor real:

| Situação | `vector_source` | `is_mesh_internal_z` | `status` |
|---|---|---|---|
| artefato `z_464` publicado e do ciclo corrente | `mesh_published_z_464` | `true` | `real` |
| DB presente, sem `z_464` (banco antigo / publicação falhou) | `mesh_cycles_block_norm_expansion` | `false` | `degraded` + motivo |
| DB ausente/ilegível e sem `metrics.json` | — (nada é publicado) | `false` | `degraded` + caminho no motivo |

`mesh_cycles_block_norm_expansion` é o **representante determinístico** usado
apenas como fallback: para cada um dos 15 blocos canônicos, o bloco é
preenchido com uma base fixa `±1` (SplitMix64, semente
`MESH_EXPANSION_SEED`) escalada para a norma L2 publicada em `blocks_json`.
Resultado verificável: `‖bloco‖ = norma_publicada` e
`‖v‖ = √Σnorma_b² = norm_s` (resíduo publicado em
`norms.reconstructed.*`). **Não é o `z_t` interno**; nenhum valor é inventado
fora da norma publicada, e o motivo aparece em `metrics.json`, no DB e no
metadado do módulo.

## 3. Projeção 464 → 256 (determinística)

`MeshProjector` (`service.rs`):

- matriz gaussiana `256×464` gerada por SplitMix64 + Box–Muller com semente
  fixa `MESH_PROJECTION_SEED = 0x2026111246400256` — sem tempo, PID ou host;
- duas passadas de Gram–Schmidt ⇒ linhas ortonormais
  (`orthogonality_error` publicado, tipicamente `<1e-14`);
- `y = R·x`; o mesmo vetor produz os mesmos bytes em qualquer host/run;
- `matrix_sha256` identifica a matriz; a matriz é cacheada por processo
  (`mesh_projector(out_dim)`), então o tick de 1 Hz não reconstrói 60M flops.

Por ser projeção em subespaço ortonormal, `‖y‖ ≤ ‖x‖` (contrátil), e a
identidade do módulo é `projection.output_sha256`.

### Identidades SHA-256 (prefixo de domínio + f64 LE)

| Campo | Bytes hasheados |
|---|---|
| `sha256.vector` | `"omnimind-mesh-464d/vector/v1\0"` + 464×f64 LE |
| `sha256.payload` | `"omnimind-mesh-464d/payload/v1\0"` + cycle (u64 LE) + 464×f64 LE |
| `sha256.embedding` | `"omnimind-mesh-464d/embedding/v1\0"` + N×f32 LE (o que chega ao `OMNIHOT1`) |

Nota de fidelidade: o vetor hasheado é o vetor **como lido** (`serde_json`
faz o parse dos f64). Para o artefato JSON, o arquivo em disco é a fonte; o
`sha256` publicado identifica exatamente os valores lidos pelo serviço.

`omnimind-mesh` e `omnimind-workspace-core` habilitam `serde_json` com
`float_roundtrip` (`crates/omnimind-workspace-core/Cargo.toml`), garantindo
parse exato e coincidência de `sha256.vector` com resíduo `0.0` na VM atual.
O artefato também publica `vector_f64_le_hex` para conferência byte a byte.
Detalhes em [`RUNTIME_MESH_VECTOR.md`](RUNTIME_MESH_VECTOR.md) §6.

## 4. Metadados do módulo `mesh.464d`

`SharedWorkspace::write_module_state("mesh.464d", embedding_256, meta, …)`
com `meta` contendo:

- `source="mesh_state"`, `status`, `cycle`/`mesh_cycle`, `mesh_status`,
  `dim=464`, `embedding_dim`;
- `vector_source`, `is_mesh_internal_z`, `vector_semantics` (o aviso quando
  derivado), `sha256`/`vector_sha256`/`payload_sha256`;
- `projection` (method, seed, in/out dim, `matrix_sha256`,
  `orthogonality_error`, `output_sha256`, `output_l2_norm`, `deterministic`);
- `norms.published` (`norm_s`, `norm_R`, `norm_C`, `norm_proj64`, `norm_lift`,
  `projection_residual`, `norm_ratio`, `clinical_norm`, `regulatory_norm`) e
  `norms.reconstructed` (norma do vetor, normas por classe, resíduo máximo por
  bloco, `norm_s_abs_delta`);
- `contracts` (`ok`, `res_N2`, `res_RC`, `w_orth`, `n2_dev`, `r2_dev`,
  `c_fixed_point`, `c_lipschitz`);
- `blocks` (15 normas) e `block_norms_reconstructed`, `map10d`, `operator`;
- `machine_id`/`machine_id_source` (identidade da máquina do workspace),
  `sinthoma` (13ª casa vinda do `dodecatiad_live` do mesmo ciclo, quando
  houver), `run_id` da malha, `provenance` (path, fonte, tabela, ciclo, ts,
  anchor/state source, parquet, env vars, artefato, `read_at`), `reason`.

## 5. Persistência

### `metrics.json` → `domain.mesh_464d`

*(Nota atual 2026-12-15: `omnimind-mesh` já publica `z_464` diretamente e o
`workspace/metrics.json` vivo reporta `status: "real"`, `vector_source: "mesh_published_z_464"`,
`is_mesh_internal_z: true`. O JSON abaixo ilustra o modo fallback histórico quando
apenas `blocks_json` está presente.)*

```json
{
  "module": "mesh.464d",
  "status": "degraded",
  "reason": "omnimind-mesh não publica z_464 (apenas mesh_cycles/metrics.json): …",
  "published": true,
  "cycle": 2356,
  "dim": 464,
  "embedding_dim": 256,
  "vector_source": "mesh_cycles_block_norm_expansion",
  "is_mesh_internal_z": false,
  "sha256": {"vector": "...", "payload": "...", "embedding": "..."},
  "projection": {"method": "deterministic_gaussian_gram_schmidt_v1",
                 "seed": "0x2026111246400256", "in_dim": 464, "out_dim": 256,
                 "matrix_sha256": "...", "orthogonality_error": 3.4e-15,
                 "output_sha256": "...", "output_l2_norm": ..., "deterministic": true},
  "norms": {"published": {...}, "reconstructed": {...}},
  "contracts": {...}, "blocks": {...}, "map10d": [...],
  "mesh": {"run_id": "...", "status": "operational", "operator": "R", ...},
  "machine_id": "...", "sinthoma": {...}, "origin": {...}, "notes": [], "units": {...}
}
```

Sem ciclo executado: `status="absent"`, `reason="no_cycle_yet"`.

### SQLite (`state.sqlite` do workspace)

Migrações idempotentes (`ensure_column`):

| Tabela | Colunas novas |
|---|---|
| `service_metrics` | `mesh_cycle INTEGER`, `mesh_dim INTEGER`, `mesh_sha256 TEXT`, `mesh_status TEXT` (uma linha por tick, como antes) |
| `workspace_snapshots` | `mesh_json TEXT` (documento completo do ciclo), `mesh_sha256 TEXT` |

`read_json.service_metrics.text_value` também carrega `mesh_464d` dentro do
resumo do ciclo, e `--status` expõe `mesh_464d` (último `mesh_json` não nulo)
sem escrever nada.

### Frame `OMNIHOT1`

`/dev/shm/omnimind_workspace.bin` passa a carregar `modules["mesh.464d"]`
(array de 256 floats), `header.module_count` cresce em 1 e o `payload_sha256`
do frame muda com ele.

## 6. Honestidade (o que nunca acontece)

- **Nunca** `operational` sem fonte: DB/`metrics.json` ausentes ⇒
  `status="degraded"`, `published=false`, `cycle=null`, `sha256=null`,
  caminho no motivo, sem módulo no workspace e sem linha inventada no frame.
- **Nunca** vetor inventado: sem `blocks_json` completo não há módulo
  (`sem vetor 464D publicável: blocks_json sem N de 15 blocos…`).
- **Nunca** `is_mesh_internal_z=true` para o representante derivado.
- **Nunca** artefato de ciclo antigo projetado como se fosse o corrente
  (nota `stale` explícita).
- Ciclo da malha `degraded` ou `contracts_ok=false` ⇒ `status="degraded"` com
  o motivo declarado pelo produtor.

## 7. Testes

`crates/omnimind-workspace-core/tests/mesh_464d_workspace_ingestion.rs`
(9 testes): partição 464 = 368 + 96 e offsets contíguos; ortonormalidade e
determinismo do projetor; expansão que preserva as 15 normas; DB-only
(módulo + frame + `service_metrics` + `mesh_json` + `metrics.json` + status
read-only); `z_464` publicado (464 valores) usado verbatim com `sha256`
preservado; artefato stale ignorado; mesh ausente ⇒ `degraded` sem módulo;
fallback `metrics.json`-only; `OMNI_MESH_STATE` respeitado.

## 8. Operação

```bash
# build release (target dir do agente)
CARGO_TARGET_DIR=target \
  cargo build --release -p omnimind-workspace-core --bin omnimind-workspace-service

# smoke com a malha real rodando (state dir/shm isolados)
CARGO_TARGET_DIR=target \
  cargo run --release -p omnimind-workspace-core --bin omnimind-workspace-service -- \
  --ticks 3 --interval-ms 200 \
  --state-dir $OMNIMIND_RUN_ROOT/workspace-mesh-smoke \
  --shm-path $OMNIMIND_RUN_ROOT/workspace-mesh-smoke/omnimind_workspace.bin
```

O serviço da malha deve estar vivo (`$OMNIMIND_RUN_ROOT/mesh/state.sqlite`
crescendo). `--status` no mesmo `--state-dir` mostra `mesh_464d.cycle`,
`sha256.payload` e `projection` sem escrever.

`out_dim = embedding_dim`; dimensões acima de 464 não têm projeção válida e
viram `degraded` com o motivo (`projetor 464→N indisponível: projeção
inválida`), sem módulo.

## 9. Evidência executada (2026-12-12, VM L4)

Ambiente: `omnimind-mesh-service` real rodando
(`--ticks 0 --interval-ms 1000 --state-dir $OMNIMIND_RUN_ROOT/mesh`, pid
334533, run `mesh-18f08a1f797b7c00-51ac5`), `CARGO_TARGET_DIR=target`.

### Build e testes

```
cargo build --release -p omnimind-workspace-core --bin omnimind-workspace-service   → exit 0
cargo test -p omnimind-workspace-core -p omnimind-shm                              → exit 0
  omnimind-shm:            10 unit + 5 integração      = 15 passed, 0 failed
  omnimind-workspace-core: 7 critical_sinks + 7 dodecatiad_workspace_ingestion
                          + 3 hf_parquet_ingestion + 9 mesh_464d_workspace_ingestion
                          + 4 omnihot1_roundtrip + 6 phi_cache_priority
                          + 11 phi_honesty_and_machine + 16 workspace_core
                          + 6 workspace_service                 = 69 passed, 0 failed
```

### Smoke com a malha real (3 ciclos)

```
omnimind-workspace-service --ticks 3 --interval-ms 200 \
  --state-dir $OMNIMIND_RUN_ROOT/workspace-mesh-smoke \
  --shm-path  $OMNIMIND_RUN_ROOT/workspace-mesh-smoke/omnimind_workspace.bin
cycle=1 ok=true status=operational modules=15 frame=47948B  verify=true dur=0.221s
cycle=2 ok=true status=operational modules=15 frame=69427B  verify=true dur=0.073s
cycle=3 ok=true status=operational modules=15 frame=91838B  verify=true dur=0.125s
done status=completed cycles=3 ok=3 failed=0            → exit 0
```

`metrics.json` (`domain.mesh_464d`, ciclo da malha 2838):

```
status=degraded  published=true  cycle=2838  dim=464  embedding_dim=256
vector_source=mesh_cycles_block_norm_expansion  is_mesh_internal_z=false
reason="omnimind-mesh não publica z_464 (apenas mesh_cycles/metrics.json): …"
sha256.vector  = 1fc6c7bb07671dcf5030bd0f0f9eae7b9b90ba7ff1a3c398a3f9ad8d832e80a7
sha256.payload = 54658098024255165dbcbf24fa8302902094b6aa714c0deba0cbdf5dddda2e70
sha256.embedding = a5cdbefb8b677b2a2848eaa2416e3847755f27286c2ab49c455da3407ec1ef5c
projection = deterministic_gaussian_gram_schmidt_v1 464→256
             seed=0x2026111246400256
             matrix_sha256=b2414f29f28633afbdbdd6714e7c67d582a08ca387ee230813de27437b7d92a0
             orthogonality_error=1.11e-15  output_l2_norm=6.20071138486903
norms.published.norm_s = 7.94731127138465
norms.reconstructed    = {vector_l2_norm: 7.947311271384646,
                          block_norms_max_abs_residual: 1.33e-15,
                          norm_s_abs_delta: 3.55e-15}
contracts = {ok: true, res_N2: 0.0, res_RC: 0.0, w_orth: 4.66e-15, c_lipschitz: 0.7}
sinthoma  = {house: malkuth, value: 0.6675216219479095, published: false}
mesh      = {run_id: mesh-18f08a1f797b7c00-51ac5, status: operational,
             operator: N, blocks: 15}
machine_id = omnimind-machine-v1:2a07fc857d19df8277d98f9c24067ae2
```

`state.sqlite`:

```
service_metrics: 3 linhas
  (cycle 1, mesh_cycle 2837, mesh_dim 464, sha 119e2424…46f, degraded)
  (cycle 2, mesh_cycle 2837, mesh_dim 464, sha 119e2424…46f, degraded)
  (cycle 3, mesh_cycle 2838, mesh_dim 464, sha 54658098…e70, degraded)
workspace_snapshots: 3 linhas, mesh_json 5090–5097 B cada
  mesh_json.sha256.payload == metrics.domain.mesh_464d.sha256.payload  → true
```

Frame `OMNIHOT1` (`$OMNIMIND_RUN_ROOT/workspace-mesh-smoke/omnimind_workspace.bin`):

```
magic=OMNIHOT1  header_len=228  payload_len=91594
header.cycle=3  header.module_count=15  header.payload_sha256 verificado → true
payload.modules["mesh.464d"] = 256 floats, ‖·‖=6.200711392486966
modules = 12×dodeca.* + host_signal + workspace_state + mesh.464d
```

`--status` (somente leitura): `read_only=true`, `db_open_mode=immutable`,
`counts={service_runs:1, service_metrics:3, workspace_snapshots:3}`,
`mesh_464d.cycle=2838`, `mesh_464d.sha256.payload=54658098…e70`,
`projection.matrix_sha256=b2414f29…`; mtimes de `state.sqlite`,
`metrics.json` e do frame **inalterados** (o comando não escreve nada).

### Ausência de malha (degraded, sem vetor)

```
OMNI_MESH_STATE=$OMNIMIND_RUN_ROOT/does-not-exist/state.sqlite \
  omnimind-workspace-service --ticks 1 --interval-ms 100 \
  --state-dir $OMNIMIND_RUN_ROOT/workspace-mesh-absent2 …
cycle=1 ok=true status=degraded modules=14 frame=41997B verify=true   → exit 0
```

```
metrics.status=degraded  cycles_ok=1  last_success=true
domain.mesh_464d = {status: degraded, published: false, cycle: null,
                    dim: 464, embedding_dim: 256, is_mesh_internal_z: false}
reason = "$OMNIMIND_RUN_ROOT/does-not-exist/state.sqlite não existe;
          …metrics.json não existe"
degraded_reasons = ["mesh_state ausente/ilegível: …"]
service_metrics: (cycle 1, mesh_cycle NULL, mesh_dim 464, mesh_sha256 NULL, degraded)
frame: 14 módulos, sem "mesh.464d"  (nenhum vetor inventado)
```
