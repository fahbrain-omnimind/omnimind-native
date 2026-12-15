# Malha psicanalítica 464D nativa (`omnimind-mesh`)

Crate + serviço Rust que porta a **malha psicanalítica 464D** para o runtime
nativo do `omnimind-native`, com banco **próprio da máquina** (`state.sqlite`
WAL + lake Parquet) e telemetria real (CPU/GPU/RAM). Não há Qdrant, não há
import de Python em runtime e não há dependência de dado/baseline do i5.

## 1. Fonte canônica

- **Estrutura e operadores**: `/content/omnimind-kilombo`,
  `src/cognitive/psychoanalytic_mesh.py` (`SovereignPsychoanalyticMesh`,
  `apply_inrc_to_submodels`, `_map_mesh_to_10d`) e os testes
  `tests/cognitive/test_psychoanalytic_mesh*.py`.
- **Camada algébrica linear** (`seed_matrix`, `W` ortogonal 464×464,
  projeção `X64` 64×464, contratos `res_N2`/`res_RC`/`w_orth`): variação de
  VM em `omni_worker/.../mesh_464d.py`, usada aqui **apenas como comparação**
  e como camada de projeção/contrato — a estrutura de 15 sub-redes e a
  semântica dos operadores vêm do kilombo.
- Nenhum dado, banco, `acervo_hypergraph.sqlite` ou baseline do i5 é lido,
  copiado ou embarcado.

## 2. Estrutura: 464 = 368 clínicos + 96 regulatórios

15 sub-redes na ordem canônica do kilombo (`z_t = concat(...)`):

| # | bloco | dim | classe | geometria |
|---|---|---|---|---|
| 1 | freud | 64 | clínico | vetor |
| 2 | ferenczi | 64 | clínico | matriz 8×8 |
| 3 | klein | 32 | clínico | vetor |
| 4 | winnicott (`z = α·s_true + β·s_false`) | 32 | clínico | par |
| 5 | dolto | 64 | clínico | matriz 8×8 |
| 6 | lacan | 16 | clínico | simplex |
| 7 | groddeck | 32 | clínico | vetor (+ tensão) |
| 8 | nasio_pain (E; B 32×32 interno) | 32 | clínico | vetor |
| 9 | nasio_rev | 32 | clínico | vetor |
| 10 | epistemic | 16 | regulatório | vetor |
| 11 | conflict | 16 | regulatório | vetor |
| 12 | operational_fatigue | 16 | regulatório | vetor |
| 13 | recovery_relief | 16 | regulatório | vetor |
| 14 | confabulation_alarm | 16 | regulatório | vetor |
| 15 | social_validation | 16 | regulatório | vetor |

Subgrupos históricos preservados: 272 clássicos (F+Fe+K+W+D+L) + 32
Groddeck + 64 Nasio = **368 clínicos**; 64 meta (E,C,OF,RR) + 32 alarme
(CA,SV) = **96 regulatórios**.

O bloco Winnicott é mantido como par `(s_true, s_false)` 32+32 e composto
como `α·s_true + (1−α)·s_false`; `α` é a qualidade de holding do ciclo
(derivada de RAM livre/telemetria). Groddeck guarda também a tensão somática
e Nasio guarda `B` (32×32) — internos ao bloco, fora do vetor 464, como no
kilombo.

## 3. Álgebra

### 3.1 Operadores INRC por bloco (kilombo)

- **N** (negação, involutiva): `−x` em vetores; `1−x` em matrizes [0,1]
  (Ferenczi, Dolto); `flip` no ponteiro de Lacan; `1−t` na tensão somática;
  negação de `fantasy_polarity`.
- **R** (reciprocidade, involutiva): transposição 8×8 (Ferenczi, Dolto e
  `nasio.B`); troca `s_true ↔ s_false` (Winnicott); troca de índices
  pares/ímpares (Lacan); `−x` em Klein, Groddeck, Nasio E e nas seis
  regulatórias; **identidade no FreudNet** (como no kilombo); `R` também fixa
  `fantasy_polarity = −1` (escalar interno, não entra no vetor 464).
- **C** (compensação): contração afim para o basal
  `x ↦ a·x + (1−a)·basal`, com `a ∈ {0.0, 0.3, 0.4, 0.7}` por bloco:
  - Freud/Klein/Groddeck/6 regulatórias: `0.3·x`;
  - Ferenczi: `0.4·x + 0.48` (basal 0.8);
  - Dolto/Winnicott true: `0.7·x + 0.15` (basal 0.5); Winnicott false: `0.2·x`;
  - Lacan: `0.3·x + 0.7·e₀` (basal one-hot);
  - Nasio E: `0·x` (basal 0); `nasio_rev.drive_vector` é **invariante** sob C
    (o kilombo só zera `fantasy_polarity`); `B` não é contraído.

Contratos testados (`StructuredMesh::contracts`):

| contrato | valor medido | tolerância |
|---|---|---|
| `N² = I` por bloco | `n2_dev` | ≤ 1e-9 (exato em quase todos; complemento tem 1 ulp) |
| `R² = I` por bloco | `r2_dev` | ≤ 1e-9 (exato: negação/flip/transposição/troca) |
| `C(basal) = basal` | `c_fixed_point` | ≤ 1e-9 |
| `Lip∞(C) ≤ 0.7 < 1` | `c_lipschitz` | ≤ 0.7 (medido por bloco) |

`C` não é involutiva por definição: é uma contração com ponto fixo basal;
`C^k → basal` é verificado com 40–60 iterações.

### 3.2 Camada linear (projeção e contratos isométricos)

Sobre o `z_t` composto, o crate mantém a camada algébrica de 464D:

- `W` (464×464) ortogonal determinística por semente (`seed_matrix`, QR por
  refletoras de Householder, sem RNG global; convenção `Q·diag(sign diag R)`).
- `I(s) = s`, `N(s) = −s`, `R(s) = W·s`, `C(s) = −W·s`; `apply`, `orbit`
  (`N` com fechamento de paridade), `project_64 = X64·s`,
  `project_464 = X64ᵀ·x64` (rejeita dimensão errada/NaN/inf → `None`).
- `verify`/`assert_contracts`: `res_N2 ≤ 1e-9`, `res_RC ≤ 1e-9`,
  `w_orth = max|WᵀW−I| ≤ 1e-9`, `|norm_ratio−1| ≤ 1e-9`. `res_RC` é
  exatamente 0 porque `N(R(s))` e `C(s)` seguem o mesmo caminho de cálculo.
- `X64` (64×464) tem linhas ortonormais: `X64·X64ᵀ = I₆₄` (≤ 1e-12),
  `project_464∘project_64` fixa o subespaço 64D (≤ 1e-12), e a projeção é
  não-expansiva (`‖P s‖ ≤ ‖s‖`, Pitágoras testado).

### 3.3 Mapa clínico 10D

`map_10d` porta `_map_mesh_to_10d`: `[phi, psi, omega, theta, upsilon, xi,
zeta, eta, kappa, lambda]` a partir do estado estruturado (tensão Freud,
conectividade Ferenczi, true self, individuação Dolto, dominância do false
self, tensão Groddeck, `1−clivagem`, polarização Klein, posição EP/D,
sublimação lacaniana). O vetor é persistido em `map10d_json`.

## 4. Ciclo do serviço

1. Telemetria real: `/proc/stat` (delta de CPU), `/proc/meminfo`,
   `/proc/loadavg`, `nvidia-smi` (utilização, VRAM, temperatura). Ausência de
   GPU ⇒ `degraded` com motivo (nunca zero inventado).
2. Drive do ciclo (excitação, trauma, agressão, holding/handling,
   castração/triangulação, falta, injúrias, pulsão, 6 sinais meta) derivado
   dessas medidas — o estado é **dirigido pela máquina**, não por baseline.
3. Operador INRC do ciclo em rotação `R, N, C, I` (`cycle_operator`), para
   exercitar todos; o operador é persistido por ciclo.
4. `StructuredMesh::evolve`: aplica o operador e a dinâmica limitada
   (tanh/softmax/clamp) respeitando a geometria de cada bloco. Isto porta a
   **álgebra/estrutura/contratos**, não o treino Torch do kilombo.
5. Compõe `z_t` (464), mede normas, projeção 64, resíduo de subespaço,
   contratos de bloco e contratos lineares.
6. Publica o **vetor interno `z_464`** do ciclo: artefato atômico
   `mesh_z_464.json`, linha em `mesh_vectors`, coluna `vector`
   (`fixed_size_list<f64,464>`) da partição Parquet e bloco `domain.vector` do
   `metrics.json` — contrato completo em
   [`RUNTIME_MESH_VECTOR.md`](RUNTIME_MESH_VECTOR.md).
7. Persiste SQLite + Parquet e publica `metrics.json` atômico.

## 5. Banco e Parquet (cada máquina tem seu banco)

- `state.sqlite` em `--state-dir` (padrão `/tmp/omnimind/run/mesh`):
  `journal_mode=WAL`, `synchronous=NORMAL`, `busy_timeout=5s`.
  Tabelas: `service_runs`, `service_metrics`, `mesh_cycles`, `mesh_vectors`,
  `service_state`.
- `mesh_vectors` guarda o vetor publicado por ciclo (`cycle_id` =
  `mesh_cycles.id`, `vector_json` com os 464 f64, `sha256`, `payload_sha256`,
  `blocks_json`, `contracts_json`, `artifact_path`, `machine_id`), na mesma
  transação de `mesh_cycles`.
- `mesh_cycles` guarda por ciclo: status, dim/proj, normas
  (`norm_s/norm_r/norm_c/norm_proj64/norm_lift/projection_residual`),
  contratos lineares (`res_n2/res_rc/w_orth/norm_ratio`), estrutura
  (`operator`, `clinical_norm`, `regulatory_norm`, `n2_dev`, `r2_dev`,
  `c_fixed_point`, `c_lipschitz`, `blocks_json`, `map10d_json`),
  proveniência (`anchor_source`, `state_source`, `anchor_norm`, `anchor_nodes`),
  telemetria (`cpu_busy`, RAM, GPU), `parquet_path`, `vector_sha256`,
  `vector_path`, `reason`, e o contrato de loss/falso self
  (`loss_local`, `loss_max`, `loss_normalized`, `loss_total`, `loss_val`,
  `loss_inv`, `false_self_dominance/alpha/beta`, `loss_regime`,
  `operational_confidence`, `loss_components_json`, `loss_warnings_json`) —
  ver [`RUNTIME_MESH_LOSS.md`](RUNTIME_MESH_LOSS.md).
- `service_metrics` publica 44 pares chave/valor por ciclo (normas,
  contratos, operador, estrutura, telemetria, duração e os 12 pares do
  contrato de loss/falso self).
- Lake Parquet: `parquet/mesh_cycles/dt=YYYY-MM-DD/run=<run_id>/part-<cycle>.parquet`,
  uma partição imutável por ciclo, compressão Snappy, escrita atômica
  (`.tmp`+fsync+rename). Schema `omnimind-mesh-cycle/v3` com 54 campos
  (espelhando `mesh_cycles`, incluindo os 13 campos de loss) **mais** a
  coluna `vector` `fixed_size_list<float64, 464>`; partições `v2`
  (41 campos, com vetor, sem loss) e `v1` (40 campos, sem vetor) continuam
  legíveis. Cada ciclo relê a própria partição e marca
  `verified_roundtrip`.

## 6. Serviço

```bash
crates/omnimind-mesh/src/bin/omnimind-mesh-service.rs
  --ticks N            # 0 = infinito (padrão)
  --interval-ms MS     # padrão 1000
  --state-dir PATH     # padrão /tmp/omnimind/run/mesh
  --seed N             # semente de W (hex ou decimal; padrão 0x20261102)
  --anchor-db PATH     # SQLite de âncora LOCAL (opcional, fail-open)
  --once               # um ciclo e sai
  --status             # JSON de status, somente leitura (não escreve)
  --vector-sha PATH    # dim/ciclo/sha256 de um mesh_z_464.json (não escreve)
```

- `metrics.json`: schema do `docs/RUNTIME_CONTRACT.md`
  (`service,status,pid,started_at,updated_at,build,state_dir,db_path,
  cycles_total,cycles_ok,cycles_failed,last_cycle,last_success,last_error,domain`).
  `domain.structure` traz contagem/dims, normas clínica/regulatória,
  operador, contratos de bloco, normas por bloco e mapa 10D;
  `domain.telemetry` traz CPU/RAM/GPU com fonte e motivo quando ausente;
  `domain.vector` traz `path`, `sha256.vector`/`payload`/`blocks`, `cycle`,
  `cycle_id`, normas, 15 normas por bloco, contratos e `published`;
  `domain.loss` traz `loss_local`, `loss_max`, `loss_normalized`,
  `loss_total`, `false_self_dominance` (com `raw`/`saturated`), `regime`,
  `operational_confidence`, componentes, pesos, warnings e constantes do
  contrato.
- `--status` abre o SQLite em `mode=ro`/`immutable=1` (sem criar `-wal`/
  `-shm`), lê `metrics.json`, contagens, último ciclo e lake; retorna
  `read_only=true`, `writes=0`. Sem nada no diretório: `status=absent`.
- SIGTERM/SIGINT encerram graciosamente, fecham o run com `status=stopped`,
  publicam métricas finais e saem com código 0.

## 7. Âncora local (sem i5)

`read_anchor` só lê SQLite apontado por `--anchor-db` ou
`OMNI_MESH_ANCHOR_DB`; não existe caminho default (em particular nada de
`/content/acervo_vetorizado/acervo_hypergraph.sqlite`). Esquemas aceitos:
`nodes(nid,ntype)+edges(src,dst)` (peso `log1p(grau)`, normalizado) ou
`anchor_nodes(nid,weight)`. Falha/ausência ⇒ `None` e o serviço opera com
`anchor_source="none"`/`state_source="structured_kilombo"` — honesto, nunca
inventa vetor.

## 8. Testes

`cargo test -p omnimind-mesh` cobre:

- `tests/structure_kilombo.rs` — 15 blocos, 464=368+96, offsets, 272
  clássicos; `N²=I`, `R²=I`, `C(basal)=basal`, `Lip(C)≤0.7`; semântica por
  bloco (transposição, complemento, paridade, zero do Nasio E, decaimento de
  tensão); órbita `C^k → basal`; evolução limitada e simplex de Lacan; mapa
  10D.
- `tests/algebra_parity.rs` — identidades da camada linear, `W` ortogonal
  (inclui cross-check independente por Gram–Schmidt), isometria, órbitas,
  `assert_contracts`, `to_list` `%.12g`.
- `tests/projection_464_64.rs` — `X64X64ᵀ=I₆₄`, lift/fold, rejeição de
  entrada inválida, não-expansão e Pitágoras.
- `tests/parquet_roundtrip.rs` — 3 partições, schema v3 de 54 campos
  (incluindo `vector` `fixed_size_list<f64,464>` e os 13 campos de loss),
  round-trip bit-exato do vetor e do loss, partições v1 (40 campos) e v2
  (41 campos) ainda legíveis, vetor nulo como ausente, nulos e motivos
  preservados, sem `.tmp` vazado.
- `tests/loss_contract.rs` — contrato de loss/falso self no serviço real:
  `loss_normalized` reconstruível de `loss_local/loss_max`, dominância
  `≤ 25` (nunca `1e6`), `alpha+beta=1`, regime coerente, 12 chaves em
  `service_metrics` por ciclo, Parquet v3 bit-exato, `domain.loss`,
  metadado `loss` do `z_464`, `--vector-sha` e migração idempotente de
  banco legado.
- `tests/vector_artifact.rs` — vetor `z_464` publicado: 464 valores finitos,
  15 normas, contratos, `sha256` recalculado com prefixo literal do workspace,
  round-trip JSON/SQLite/Parquet bit-exato, `sha256` estável após reinício de
  processo, leitura no formato do workspace (ciclo corrente) e `--status`
  somente leitura.
- `tests/persistence_status.rs` — WAL, 3 ciclos, chaves de contrato por
  ciclo, status read-only (mtime e arquivos inalterados), fallback SQLite,
  histórico append-only entre runs.
- `tests/service_smoke.rs` — 3 ciclos reais: DB/Parquet/metrics coerentes,
  operadores R/N/C, contratos fechados, estrutura e telemetria publicadas.
- `tests/sigterm_shutdown.rs` — parada graciosa com run `stopped`.
- `tests/anchor_local.rs` — âncora local, uso pelo serviço, DB quebrado
  fail-open e ausência de default i5.

## 9. Evidência (2026-12-12, VM L4)

### Contrato de loss/falso self (novo)

`cargo test -p omnimind-mesh` → **89 testes, 0 falhas** (43 unit + 46 de
integração; baseline anterior: 79). `cargo build --release -p omnimind-mesh
--bin omnimind-mesh-service` → exit 0. Smoke real de 3 ciclos (`--ticks 3
--interval-ms 50`): `loss_normalized` `0.278/0.332/0.346`, `loss_max=1.30`,
`false_self_dominance` `0.118` (cap 25), ciclo 2 em `colapso` por tensão
somática `0.910 > 0.8` com warning persistido, confiança `0.390`; Parquet v3
e `mesh_z_464.json → loss` idênticos ao SQLite. Comandos, tabela e amostras
em [`RUNTIME_MESH_LOSS.md`](RUNTIME_MESH_LOSS.md) §4.

### Vetor `z_464` publicado (contrato novo)

`cargo test -p omnimind-mesh` → **79 testes, 0 falhas** (inclui
`vector_artifact` e `parquet_roundtrip` v2); `cargo test --release` idem.
Smoke de 3 ciclos publicou `mesh_z_464.json` (19 854 B) com
`sha256.vector = cf7a4dfa12924577cabf89827ab8c5d06d39193b748c75dcf335675579b42cc5`
no ciclo 3; o workspace real passou a publicar `mesh.464d` com
`is_mesh_internal_z=true`, `status=real`, `block_norms_max_abs_residual=0.0`.
Números, comandos e a nota de parser (1 ULP) em
[`RUNTIME_MESH_VECTOR.md`](RUNTIME_MESH_VECTOR.md) §8.

### Evidência anterior (agregados, sem vetor)

- `cargo build --release -p omnimind-mesh --bin omnimind-mesh-service` → exit 0
  (`build=d577ee525cf7`).
- `cargo test -p omnimind-mesh` → **65 testes, 0 falhas** (10 binários de
  teste: 30 unit + 35 de integração) — histórico, antes do vetor publicado; `cargo test --release` idem (smoke de
  3 ciclos em 0,66 s).
- Smoke real `--ticks 3 --interval-ms 50` → exit 0, `status=operational`,
  ciclos 1–3 com operadores `R, N, C`; `res_N2=0`, `res_RC=0`,
  `w_orth=4.66e-15`, `n2_dev ≤ 5.6e-17`, `r2_dev=0`, `c_fixed=0`,
  `c_lipschitz=0.7`; `parquet_ok=true` nos 3 ciclos; duração 55–65 ms/ciclo.
- SQLite: `mesh_cycles=3`, `service_metrics=96` (32 por ciclo), `journal=wal`.
- Parquet: 3 partições `dt=2026-12-12/run=<run_id>/part-00000{1,2,3}.parquet`
  (~15 KB cada), 3 linhas, lidas de volta por `examples/lake_dump`
  (round-trip bit-exato).
- `--status` → exit 0, JSON com `read_only=true`, `writes=0`, contagens,
  `journal_mode=wal`, último ciclo e lake; `mtime` do `state.sqlite`
  inalterado e nenhum `-wal`/`-shm` criado. Diretório vazio → `absent` sem
  criar arquivos.
- SIGTERM em `--ticks 0` → run `stopped`, `stopped_by_signal=true`,
  `ended_at` preenchido, exit 0 (52 ciclos executados no teste real).
- `--once` → 1 ciclo, exit 0; argumento inválido → exit 2.

Build sempre com `CARGO_TARGET_DIR=/tmp/omnimind/target-agent-g` para não
disputar lock com outros agentes.

## 10. Fronteiras

- Dono exclusivo: `crates/omnimind-mesh`; o `Cargo.toml` raiz só recebeu o
  membro `crates/omnimind-mesh`.
- `runtime/manifest.yaml` **não** foi editado (o orquestrador registra
  `omnimind-mesh`/`omnimind-mesh-service`, `run_id=mesh`,
  `db_path=/tmp/omnimind/run/mesh/state.sqlite`,
  `metrics_path=/tmp/omnimind/run/mesh/metrics.json`).
- Sem commit/push.
