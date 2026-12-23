# Proposta de código — eixo autonomo `dodecatiade_IIT`

**Doc:** `hermes_dodecatiade_iit_code_proposal_20261223`
**Data:** 2026-12-23 (UTC)
**Autor:** Arquiteto de Código do eixo autonomo `dodecatiade_IIT`
**Base:** `docs/reports_runtime/audits_20261221_22/hermes_dodecatiad_iit3_iit4_exploratory_20261223.md` (critérios C1–C13, testes T1–T8)
**Status:** proposta de código, sem edição de código existente. A única escrita nesta etapa é este relatório.

---

## 0. Sumário executivo

1. **Não existe, no código atual, um acoplamento causal entre `d12/d13/d15/d27/q19` e os 4/6 nós do daemon.** Os cinco objetos são vetores/features de 12/13/15/27/19 dims produzidos em `crates/omnimind-kernel-core/src/crossdomain_ingest.rs` (L36–131, L569–690). Os 4/6 nós são um substrato PyPhi construído em `scripts/iit4_mesh_offline_v2.py` a partir de canais de runtime (`RECORTES_META`, L497–518; `_run_pyphi_on_matrix`, L329–458). Não há chamada que passe `d*` para `pyphi.Substrate`/`estimate_substrate`, nem que passe o substrato para `d*`.
2. **O `phi` de `dodecatiad_live.json` nasce em `crates/omnimind-integration-loop/src/loop_engine.rs` (L1366–1380)** como heurística sobre a norma de embeddings agregados dos módulos, não como IIT 3.0/4.0, não como PyPhi e não com `signed_phi`/`ii`/partição. Ele é copio para `dodecatiad_snapshots.phi` e para a coluna `phi` do Parquet por `crates/omnimind-integration-loop/src/federation.rs` (L649–652, L866–867, L1327–1342, L1543). Esse é o único “acoplamento” observado: reuso da chave numérica `phi`, não causalidade IIT.
3. **`crates/omnimind-iit` calcula outra grandeza**: Φ* gaussiano contínuo em nats (`iit.phi_star.gaussian.oizumi_amari_2016`, L54–56), sobre canais de `/proc/stat`, com MIP gaussiano. `lib.rs` (L4–22) declara IIT 3.0 exato e MIP escalável como planejados. A crate não lê `dodecatiad_live.json`, não tem TPM discreto e não publica φₛ.
4. **O esquema atual não contém os campos pedido.** `data/run/iit/state.sqlite` tem `iit_cycles` (30 colunas, 14.447 linhas na última leitura) e `service_metrics` (317.831 linhas); **não existe** `dodecatiad_iit_cycles` (consulta retornou 0). `data/run/integration-loop/federation/dodecatiad_live.sqlite` tem `dodecatiad_snapshots` (218 linhas) com apenas `phi/psi/sigma/epsilon/omega/gamma/zeta/maat`. O `metrics.json` do serviço IIT tem `domain.phi`/`domain.mip` (Φ* gaussiano), sem `signed_phi`, `ii(s)`, `state_margins`, `runner_up`, `tied`, `partition_score`, `partition_margin`, `reasons` de SIA, `mip_search` PyPhi, `shortcircuit_sia`, `layer`, `w_version/rank_w` ou `tpm_sha256`.
5. **Proposta:** tabela nova `dodecatiad_iit_cycles` (DDL verificado em SQLite de scratch), bloco `domain.dodecatiad_iit` em `metrics.json`, módulo Rust `iit4` com funções puras e persistência, e módulo Python `iit4_diag` que extrai o SIA do PyPhi 2.0 (atributos verificados na versão instalada). Os testes T1–T8 estão especificados em seção 5; **não foram reexecutados nesta etapa**.
6. **Cuidado central:** `phi_star` (nats, gaussiano) e `varphi_s` (ibits, TPM discreto) não são a mesma grandeza e não podem ser somados/mediados. O nome `phi` em `dodecatiad_live.json` é um *phi proxy*, não φₛ. A expressão “42-node mesh” está errada: 42 são features de entrada de `q19`; o substrato tem 4/6 nós após discretização/exclusões; o 464D é um perfil homólogo expandido em blocos.

**Legenda:** `[OBS]` = observado diretamente (arquivo/linha, consulta, hash, `PRAGMA`, introspecção). `[INF]` = inferência/interpretação a partir do observado. `[NVERIF]` = não verificado nesta etapa.

---

## 1. Escopo, método e o que foi lido

### 1.1 Escopo

Inspeção somente leitura de:

- `docs/reports_runtime/audits_20261221_22/hermes_dodecatiad_iit3_iit4_exploratory_20261223.md`
- `crates/omnimind-iit/src/service.rs` e `crates/omnimind-iit/src/lib.rs`
- `crates/omnimind-integration-loop/src/federation.rs`
- `scripts/iit4_mesh_offline_v2.py`
- `scripts/snn_iit4_interventional_probe_v2.py`
- `data/run/iit/state.sqlite` (somente leitura, `mode=ro`)
- `data/run/integration-loop/federation/dodecatiad_live.json`
- apoio: `crates/omnimind-kernel-core/src/crossdomain_ingest.rs`, `crates/omnimind-integration-loop/src/loop_engine.rs`, `crates/omnimind-integration-loop/src/federation.rs` (DDL/`persist_sqlite`), `data/run/integration-loop/federation/dodecatiad_live.sqlite`, `data/run/iit/metrics.json`, `data/run/integration-loop/metrics.json`

Não houve edição de arquivo do repositório. O Git mostra modificações/arquivos não rastreados **pré-existentes** da rodada de auditoria (`docs/OPERATIONAL_FLOW_BENCHMARK.md`, o JSON do probe v2, `_evidence_dodecatiad_iit/`, etc.); esses não foram tocados por esta etapa.

### 1.2 Como foi verificado

- Leitura de arquivos e linhas com `read_file`/`grep`/`sed`; consultas SQLite em `file:...?mode=ro`.
- `PRAGMA integrity_check` em ambos os SQLite: `ok`.
- `sha256sum` dos arquivos inspecionados (tabela 1.3).
- Introspecção do PyPhi instalado (`2.0.0rc5.dev74+ga01f8e9e`): versão, assinatura de `pyphi.analyze`, classe `SystemIrreducibilityAnalysis` em `pyphi/formalism/iit4/__init__.py`, `positive_part` em `pyphi/utils.py` (L158–160), e a construção do SIA em L1155–1170 / `_cap_one` em L1225–1245.
- Teste do DDL proposto em SQLite de scratch (`/root/.hermes/cache/scratch/dodecatiad_iit_schema_test3.sqlite`), não no repositório: 5 casos válidos inseridos e 8 casos inválidos rejeitados por `CHECK`.

### 1.3 Arquivos e hashes (ponto de inspeção)

| Arquivo | Linhas | SHA-256 (início) |
|---|---:|---|
| `crates/omnimind-iit/src/service.rs` | 1666 | `228dbad5d0d815b90c827b3a7921a9e50f5d10ef33a73dae52aeb349baad60aa` |
| `crates/omnimind-iit/src/lib.rs` | 180 | `92755364f9cec975039771152fe8d40326d2a066f0488d3e023fd08bd3f78bab` |
| `crates/omnimind-integration-loop/src/federation.rs` | 1792 | `5d9c1450d3579d602450144844abb31b4c2b36f30a17600ef267506341fe9239` |
| `scripts/iit4_mesh_offline_v2.py` | 655 | `7fe17b9e267468578248007541000677eff8f1fae2fb0cdeee7c3a2c6bf75e13` |
| `scripts/snn_iit4_interventional_probe_v2.py` | 147 | `a07939d3b25d045d3bcf096552a2d77e02f1782f4d4da8b8109fa2f07d02cb2d` |
| `data/run/iit/state.sqlite` | — | `a85954ad5ff04a2b01d4adfea7d551174f307c1b87dfc615ab5371a0151d3e0f` |
| `data/run/integration-loop/federation/dodecatiad_live.json` | 488 | `52b826956f1eeb5bb997443badcb323347b5a50f2baedc645ecd6c79098d0a84` |
| relatório de auditoria | 1287 | `b4f17b5213e9f46bd4952ca867a53bf05c4b529f58e5bfa031f86927e60b6434` |

Observação: `state.sqlite` e `dodecatiad_live.json` são viveis; contagens/hashes valem para o instante da inspeção. O JSON pode ser regravado pelo writer; a hash não é uma garantia de reprodutibilidade byte a byte.

---

## 2. Onde nasce (ou não nasce) o acoplamento `d12/d13/d15/d27/q19` × 4/6

### 2.1 As cinco escalas e o vetor de 42 — `[OBS]`

`crates/omnimind-kernel-core/src/crossdomain_ingest.rs`:

| Objeto | Dimensão | Construção | Linhas | Usos downstream |
|---|---:|---|---|---|
| `d12` | 12 | base sensorial; em `ingest_knowledge_domain`, `d12[i] = 0.5*obs_norm + 0.3*coh + 0.2*nov` | L37, L669–686 | base de `d13/d15/d27` |
| `d13` | 13 | `d13[..12] = d12`; `d13[12] = boundary` | L97–99 | não entra em `q19` (o boundary é inerte downstream, L794–801) |
| `d15` | 15 | `d15[..12] = d12`; `d15[12..15] = lateral(3)` | L101–103 | entrada de `q19` e de `d15[9..15]` no perfil 464D |
| `d27` | 27 | `d27[..12] = d12`; `d27[12..27] = phi15(15)` | L105–107 | entrada de `q19` |
| `q19` | 19 | `q19 = norm_L1(|W(19×42) · [D15; D27]|)`, `W[i,j]=sin(2π(i+1)(j+1)17/43)` | L63–87, L109 | atividade/ gate; 9 blocos clínicos do perfil 464D |

Detalhes observados:

- `assemble_projection` (L89–131) monta `d13`, `d15`, `d27` e chama `project_q19(d15, d27)`; `activity = max(q19)`; `signal` é `Pos` se `coverage >= 0.85`, `Mu` se `0 < coverage < 0.85`, `Neg` se `coverage == 0`; `mu_reason` documenta o corte.
- `[D15; D27]` tem 42 componentses: 15 + 27, com D12 duplicado (12) e 30 únicos (12 + 3 + 15). O “42” é a dimensão de entrada de `q19`, **não** 42 nós.
- `project_q19` (L63–87) usa um kernel senoidal de frequência produto sobre o primo 43; a observação da auditoria (9.1.8) é que `W` tem posto 19 e valores singulares ~4,636809247747616. **Não reexecutei o SVD nesta etapa**; isso é `[OBS]` do relatório, `[NVERIF]` aqui.
- `project_to_mesh_464` (L569–590) usa `q19` para 9 campos clínicos (pares/triples) e `d15[9..15]` para 6 campos reguladores. `Mesh464HomologousProfile` (L464–485) expande esses 15 blocos em 464 dimensões via `to_464d_vector` (L487–524): 9 redes clínicas (48 + 8×40 = 368) + 6 blocos reguladores × 16 = 96. Isso é um **perfil homólogo em blocos**, não uma malha de 4/6 nós.
- `ingest_knowledge_domain` (L637 em diante) constrói `d12`/`phi15` a partir de `observables`, chama `assemble_projection` e `project_to_mesh_464`, e retorna `KnowledgeDomainCoupling`. `crates/omnimind-integration-loop/src/loop_engine.rs` (L1715–1717) chama essa função para `KnowledgeDomainKind::SymbolicTelemetry`.

**Conclusão parcial `[OBS]/[INF]`:** a cadeia `d* → q19 → perfil 464D` existe e é determinística, mas é uma cadeia de *features/projeção*, não de TPM/IIT. Não há `pyphi`, `Substrate`, `estimate_substrate` ou `do()` nessa cadeia (busca por `pyphi` em `crates` só retornou `crates/omnimind-workspace-core/...`, sem uso de PyPhi).

### 2.2 O `phi` de `dodecatiad_live.json` — `[OBS]`

`crates/omnimind-integration-loop/src/loop_engine.rs` (L1366–1380):

```
let norm = compute::compute_vector_norm(&integrated);
let active = integrated.iter().filter(|&&v| v.abs() > 1e-6).count() as f64;
let phi_iit_process_raw = (norm * (1.0 + active).ln()).max(0.0);
let continuity = self.continuity_depth_proxy();
let phi_iit_raw_unbounded =
    phi_iit_process_raw * (1.0 + continuity * 0.5 + norm * 0.1);
let phi_iit_nats = compute::clamp_phi_nats(phi_iit_raw_unbounded.max(0.0));
let phi_iit_nats_capped = phi_iit_nats.clamp(0.0, PHI_IIT_NATS15_SCALE);
let phi_iit_normalized = (phi_iit_nats_capped / PHI_IIT_NATS15_SCALE).clamp(0.0, 1.0);
```

Isso é uma função da norma L2 do embedding agregado, da contagem de ativos e da profundidade de continuidade. Não há TPM, não há partição, não há causa/efeito, não há `ii(s)`, não há estado especificado. `PHI_IIT_NATS15_SCALE` é a constante de 15 nats (importada de `omnimind_consciousness`, L24; `phi_constants.rs` usa teto absoluto 774.480 nats e faixa de relatório 15 nats). O valor é “proxy de matéria/escala”, não φₛ.

A propagação para a federação:

- `federation.rs` L649–652: `phi = houses["phi"].or_else(|| houses["phi_iit_normalized"])`.
- L866–867: `federation_house_vector` mapeia 12 casas na ordem fixa `phi, psi, sigma, epsilon, lambda, omega, gamma, zeta, aleph, maat, axiom, kether` (`DODECATIAD_PARQUET_VECTOR_HOUSES`, L560–563); `vector[0]` é o `phi`.
- L1327–1342: `persist_sqlite` insere `phi` em `dodecatiad_snapshots.phi` e o payload completo em `payload_json`.
- L1543: agregação de writers usa `house("phi_iit_normalized")`.

`data/run/integration-loop/federation/dodecatiad_live.json` (inspectado): `cycle=53075`, `houses` com 83 chaves, `phi=8.878521735832349`, `phi_iit_nats=8.878521735832349`, `phi_iit_nats_capped=8.878521735832349`, `phi_iit_normalized=0.5919014490554899`, `phi_iit_nats_ceiling=15.0`, `phi_iit_nats_absolute_ceiling=774480.0`. **Não há chaves `d12/d13/d15/d27/q19`** naquele JSON. O `dodecatiad_live.sqlite` tem `dodecatiad_snapshots` com 218 linhas; a linha mais recente (cycle 53124, 2026-12-23T15:37:24.453833Z) tem `phi=8.878521735832347`, `psi=0.5550399086090586`, `sigma=0.5473565456500411`, `epsilon=0.3763803571930889`, `omega=0.75`, `gamma=0.9377367052551029`, `zeta=0.25000000000000006`, `maat=0.873808683845584`. A diferença de ciclo/valor entre o JSON (53075, 15:36:33) e o SQLite (53124, 15:37:24) é drift de writer/vivo; `[OBS]` no instante da leitura.

`[INF]` O `phi` publicado é um proxy de escala/material, com nome que imita Φ. Usá-lo como φₛ de IIT 4.0 seria erro de formalismo e de unidade (nats vs ibits; heurística vs TPM).

### 2.3 Os 4/6 nós do daemon — `[OBS]`

`scripts/iit4_mesh_offline_v2.py`:

- Docstring L5–6: “`N = 4..6` nodes per recorte”.
- `RECORTES_META` L497–518: A tem 5 candidatos, B 6, C 5, D 6. O número efetivo é `len(valid_labels)` após `_discretize_series` (L558–581), então 4/6 é possível após exclusões por cobertura/constante/degeneração; não é uma contagem fixa.
- `_run_pyphi_on_matrix` L329–458: `pyphi_estimate.estimate_substrate(bits, regime="observational", prior=0.05, node_labels=labels)`, `posterior.mean_substrate()`, `pyphi.analyze(substrate, state, formalism=formalism, ...)` em L348. O TPM é **observacional**, não interventivo.
- Cobertura L428–452: `visited` = estados únicos da matriz `bits`; `total_states = 1 << n_nodes`; `coverage_fraction = visited/total_states`; `transitions = len(bits)-1`. Isso é cobertura da matriz binária alinhada, **não** suporte do TPM nem do posterior.
- `_extract_sia_structured` L314–326: retorna apenas `available`, `sia_phi`, `cut_str`, `partition_type`, `partition_parts`. Não há `signed_phi`, `ii`, margens, `tied`, `partition_score`, `partition_margin`, `reasons`, `mip_search`, `shortcircuit_sia`.
- `run_recortes` L521–596: `bits_mat = np.column_stack(valid_cols)` (L583) e chamada por formalismo (L587–594). Os rótulos são canais de runtime (`chi_eff_norm`, `spiking_q_eta`, `music_resonance_score`, `mesh_loss`, `maat`, `aleph`, `sigma`, `epsilon`, `omega`, `zeta`, etc.), nunca `d12/d13/d15/d27/q19`.

A auditoria (9.1.6) relata “4 daemons/janela 512” e “6 daemons/janela 256” com um script `mesh_diag.py` em scratch. **Não inspecionei esse arquivo scratch**; portanto, a existência exata dos runs 4/6 no repositorio é `[NVERIF]`. O que o código do repositório mostra é a estrutura de 5/6 candidatos e a possibilidade de 4/6 após exclusão.

**Conclusão parcial `[OBS]/[INF]`:** os 4/6 são nós de um substrato PyPhi construído a partir de canais de runtime, depois de discretização e exclusão. Não são dimensões de `d*`, não são 42 e não são derivadas de `d12/d13/d15/d27/q19`. O vínculo entre os dois mundos é apenas a chave `phi` (seção 2.2) e o uso compartilhado do nome “Dodecatíade” em metadados, não uma relação causal.

### 2.4 A crate `omnimind-iit` — `[OBS]`

- `service.rs:54–56`: `PHI_METRIC_ID = "iit.phi_star.gaussian.oizumi_amari_2016"`, `PHI_UNIT = "nats"`.
- `service.rs:336–376`: `SCHEMA_SQL` cria `iit_cycles` (30 colunas) e índices; `TABLES` lista `service_runs`, `service_metrics`, `service_state`, `iit_cycles`.
- `service.rs:460–525`: `phi_from_series` e `identity_for`; `exact` só quando `brute_force` cobre todas as `2^(D-1)-1` partições; `coverage = partitions_evaluated / full_space`.
- `service.rs:579–751`: `run_cycle` amostra telemetria da máquina, calcula Φ* gaussiano, compara com `I(X_t;X_{t+1})` (teto em nats), escreve Parquet e SQLite.
- `service.rs:753–831`: `store_cycle` insere `iit_cycles` e métricas em `service_metrics`.
- `service.rs:896–1006`: `phi_doc` publica `phi.value/unit/metric_id/method/exact/search_bound/partition_coverage/normalized_by_k/ceiling/...`; não publica `signed_phi`, `ii`, `state_margins`, `runner_up`, `tied`, `partition_score`, `partition_margin`, `reasons` de SIA, `mip_search` PyPhi, `shortcircuit_sia`, `layer`, `w_version/rank_w`, `tpm_sha256`.
- `lib.rs:4–22`: roadmap — módulo C (Φ* gaussiano) implementado; módulo A (IIT 3.0 exato) e módulo B (MIP escalável) planejados.

`data/run/iit/state.sqlite` confirma: tabelas `iit_cycles` (14.447 linhas), `service_metrics` (317.831), `service_runs` (7), `service_state` (12 chaves); `iit_cycles` com `n_vars` 6 em 13.169 linhas, 5 em 1.052, 4 em 179, 3 em 42, 2 em 4, 0 em 1; `n_samples=192` em 14.446 e 0 em 1; `source` = deltas de `/proc/stat`; `method` = `brute_force` em 14.446 e `auto` em 1; status `operational` 14.444 e `degraded` 3. Não há `dodecatiad_iit_cycles`. `PRAGMA integrity_check=ok`. O banco é vivo; estas contagens são do último `SELECT`, não um retrato fixo.

`[INF]` A crate é um serviço de Φ* gaussiano sobre telemetria de CPU/RAM, não um oráculo de φₛ. Comparar `phi_star` (nats) com `varphi_s` (ibits) é erro de formalismo, como a auditoria já afirma.

### 2.5 Veredito sobre o “acoplamento”

`[INF]` Não há acoplamento causal no sentido de IIT. Há quatro objetos distintos:

1. **Features `d12/d13/d15/d27/q19`** — projeção determinística em `crossdomain_ingest.rs`; `q19` é 19 dims a partir de 42 features; o perfil 464D é uma expansão em blocos.
2. **Phi proxy do loop** — heurística em `loop_engine.rs:1366–1380`, copiada para `dodecatiad_snapshots.phi`/Parquet por `federation.rs`.
3. **Φ* gaussiano** — `omnimind-iit`, canais de `/proc/stat`, nats, MIP gaussiano.
4. **φₛ PyPhi** — `scripts/*.py`, TPM de canais de runtime (observacional no mesh, interventivo no probe v2), ibits, com SIA/diagnóstico — mas o probe v2 não exporta o diagnóstico e o mesh usa TPM observacional.

O único elo entre 1/2 e 4 é a nomenclatura/ chave `phi`; não há transformação `d* → TPM`, `TPM → d*`, nem `4/6 nós → d*`. A afirmação “d12/d13/d15/d27/q19 acoplam causalmente os 4/6 daemons” não é sustentada pelo código. Para sustentá-la, seria preciso um contrato explícito: (a) entrada `d*` ou TPM; (b) construção do substrato; (c) `do()`/regime declarado; (d) SIA com `signed_phi`, `ii`, margens, empates, partição; (e) `tpm_sha256` e `layer/n_features/n_nodes`; (f) gravção em `dodecatiad_iit_cycles`. A proposta das seções 3–5 implementa esse contrato, não a causalidade já existente.

**Correções de nomenclatura:** “42-node mesh” → “42 features de entrada para q19”; “4/6 nós de daemon” → “substrato PyPhi com 4/6 nós após discretização/exclusão de canais de runtime”; “phi do dodecatiad” → “phi proxy do loop (nats), não φₛ”.

---

## 3. Esquema exato: atual e proposto

### 3.1 Atual — `data/run/iit/state.sqlite`

`iit_cycles` (DDL em `crates/omnimind-iit/src/service.rs:336–376`; 30 colunas):

```
run_id TEXT NOT NULL
cycle INTEGER NOT NULL
ts REAL NOT NULL
status TEXT NOT NULL
source TEXT NOT NULL
n_vars INTEGER NOT NULL
n_samples INTEGER NOT NULL
sample_interval_ms INTEGER NOT NULL
tau INTEGER NOT NULL
method TEXT NOT NULL
phi_star REAL
phi_normalized REAL
mi_full REAL
ceiling_value REAL
ceiling_kind TEXT
ceiling_hit INTEGER NOT NULL
mip_m1 TEXT NOT NULL
mip_m2 TEXT NOT NULL
mip_phi REAL
partitions_evaluated INTEGER NOT NULL
spectral_lambda_2 REAL
reg_used REAL
var1_spectral_radius REAL
var1_stationary INTEGER NOT NULL
exact INTEGER NOT NULL
channels TEXT NOT NULL
channel_stats TEXT NOT NULL
duration_ms REAL NOT NULL
parquet_path TEXT
reason TEXT
PRIMARY KEY (run_id, cycle)
```

Outras tabelas: `service_metrics(ts, cycle, key, value, text_value, run_id)`, `service_runs(run_id PRIMARY KEY, started_at, ended_at, status, build)`, `service_state(key PRIMARY KEY, value, updated_at)`. Índices: `idx_iit_cycles_cycle`, `idx_iit_cycles_status`, `idx_service_metrics_cycle`, `idx_service_metrics_run_cycle`, `idx_service_metrics_ts`.

Contagens na última leitura: `iit_cycles` 14.447; `service_metrics` 317.831; `service_runs` 7; `service_state` 12 chaves. `dodecatiad_iit_cycles` **não existe** (`SELECT COUNT(*) ... = 0`). `PRAGMA integrity_check=ok`. O banco é vivo; o número de linhas cresce a cada ciclo.

`data/run/integration-loop/federation/dodecatiad_live.sqlite` tem outra tabela:

```
dodecatiad_snapshots (
  snapshot_id INTEGER PRIMARY KEY AUTOINCREMENT,
  timestamp_utc TEXT NOT NULL,
  writer_id TEXT NOT NULL,
  cycle INTEGER,
  phi REAL, psi REAL, sigma REAL, epsilon REAL,
  omega REAL, gamma REAL, zeta REAL, maat REAL,
  status TEXT,
  machine_id TEXT,
  run_id TEXT,
  payload_json TEXT NOT NULL
)
```

218 linhas; a linha mais recente tem os valores da seção 2.2. Não há `signed_phi`, `ii`, `partition`, `tpm_sha256`, `layer`, etc.

### 3.2 Atual — `metrics.json`

O `metrics.json` do serviço IIT (`data/run/iit/metrics.json`, schema `omnimind-runtime-metrics/v1`) tem, no topo: `build`, `bus_cursor`, `bus_events_acked`, `bus_integration_phi`, `cycles_failed`, `cycles_ok`, `cycles_total`, `db_path`, `domain`, `last_cycle`, `last_error`, `last_success`, `pid`, `schema_version`, `service`, `started_at`, `state_dir`, `status`, `updated_at`.

Dentro de `domain`:

| Subobjecto | Chaves observadas |
|---|---|
| `phi` | `value`, `unit`, `metric_id`, `method`, `exact`, `search_bound`, `partition_coverage`, `normalized_by_k`, `ceiling{value,unit,kind,source,fraction,hit,violation,violation_reason}`, `ceiling_hit`, `ceiling_violation`, `ceiling_reason`, `reason`, `source`, `statute` |
| `mip` | `m1`, `m2`, `phi`, `partitions_evaluated`, `spectral_lambda_2`, `source` |
| `series` | `caveat`, `channel_stats`, `channels`, `cores`, `dropped_channels`, `n_samples`, `n_vars`, `sample_interval_ms`, `source`, `tau` |
| `aggregate` | `ceiling_hits`, `cycles_with_phi`, `phi_max`, `phi_mean`, `source` |
| `run` | `cycles_total`, `dim`, `interval_ms`, `max_exact_dim`, `method`, `reg`, `run_id`, `sample_interval_ms`, `samples`, `status`, `tau`, `ticks_requested` |
| `parquet` | `last_file`, `partitions`, `root`, `rows_total`, `schema_version`, `source`, `verified_roundtrip` |
| `stationarity` | `caveat`, `reg_used`, `var1_spectral_radius`, `var1_stationary` |

Exemplo observado: `domain.phi.value=0.017035736144760394`, `unit=nats`, `metric_id=...brute_force.exact`, `exact=true`, `search_bound=exact`, `partition_coverage=1.0`, `ceiling.value=0.017035736144760394`, `ceiling.kind=mutual_information`, `ceiling_hit=false`, `ceiling_violation=false`. Esse é Φ* gaussiano, não φₛ.

**Inconsistência observada:** esse `metrics.json` aponta `db_path=/tmp/omnimind/run/iit/state.sqlite`, não `data/run/iit/state.sqlite`. O schema é o mesmo, mas o arquivo é um retrato de outro state_dir; não use esse JSON como prova do estado de `data/run/iit/state.sqlite` sem reexecutar o serviço.

### 3.3 O que falta em relação ao contrato C1–C13

| Campo pedido | Onde estaria | Situação atual |
|---|---|---|
| `signed_phi` | SIA PyPhi (`sia.signed_phi`) | ausente em `iit_cycles`, `dodecatiad_snapshots`, `metrics.json`; o probe v2 não extrai |
| `ii(s)` | `sia.intrinsic_information` | ausente |
| `state_margins` | `sia.state_margins` / `cause.state_margin` | ausente (há `stationarity`, não margens de estado) |
| `runner_up` | `sia.runner_up` | ausente |
| `tied` | `sia.tied_selections` | ausente |
| `partition_score` | `sia.partition_score` (φ normalizado antes do cap) | ausente; `metrics.domain.phi.partition_coverage` é outra coisa (partições avaliadas/total) |
| `partition_margin` | `sia.partition_margin` | ausente |
| `reasons` | `sia.reasons` / `NullResultReason` | ausente; `iit_cycles.reason` é degradação do Φ* gaussiano |
| `coverage` com denominador | `coverage{visited,total,transitions,definition,denominator}` | parcial: mesh tem `tpm_coverage{visited_states,total_states,coverage_fraction,transitions}`, mas não em `metrics.json`, não tem `definition`/`denominator` e é cobertura de matriz binária; probe tem `tpm_coverage` empirical de next-states |
| `mip_search` | `sia.config.formalism.iit.mip_search` | ausente; `iit_cycles.method` é `brute_force/auto/spectral` do Φ* gaussiano, não MIP PyPhi |
| `shortcircuit_sia` | `sia.config.formalism.iit.shortcircuit_sia` | ausente |
| `layer` (`features` vs `nodes`) | contrato do eixo | ausente; `n_vars` em `iit_cycles` é dimensão da série gaussiana, não camada |
| `w_version`/`rank_w` | q19/W | ausente |
| `tpm_sha256` | hash canônico do TPM | ausente |

### 3.4 Proposto — tabela `dodecatiad_iit_cycles`

DDL exato (testado em SQLite de scratch; ver 3.6):

```sql
CREATE TABLE dodecatiad_iit_cycles (
    run_id TEXT NOT NULL,
    cycle INTEGER NOT NULL,
    ts REAL NOT NULL,
    scale TEXT NOT NULL CHECK (scale IN ('d12','d13','d15','d27','q19')),
    formalism TEXT NOT NULL CHECK (formalism IN ('IIT_3_0','IIT_4_0_2023','IIT_4_0_2026')),
    formalism_version TEXT NOT NULL,
    tpm_regime TEXT NOT NULL CHECK (tpm_regime IN ('interventional','observational')),
    unit TEXT NOT NULL CHECK (unit IN ('bits','ibits')),
    layer TEXT NOT NULL CHECK (layer IN ('features','nodes')),
    n_features INTEGER NOT NULL CHECK (n_features >= 0),
    n_nodes INTEGER NOT NULL CHECK (n_nodes >= 0),
    state_index INTEGER NOT NULL,
    state_json TEXT NOT NULL,
    w_version TEXT,
    rank_w INTEGER,
    mip_search TEXT NOT NULL CHECK (mip_search IN ('EXACT','UPPER_BOUND')),
    shortcircuit_sia INTEGER NOT NULL CHECK (shortcircuit_sia IN (0,1)),
    workers INTEGER NOT NULL CHECK (workers > 0),
    budget_s REAL NOT NULL CHECK (budget_s > 0),
    status TEXT NOT NULL CHECK (status IN ('ok','timeout','error','null_sia')),
    phi REAL,
    signed_phi REAL,
    cause_phi_signed REAL,
    effect_phi_signed REAL,
    ii REAL,
    i_spec_json TEXT NOT NULL DEFAULT '{}',
    i_diff_json TEXT NOT NULL DEFAULT '{}',
    state_margins_json TEXT NOT NULL DEFAULT '{}',
    margin_cause REAL,
    margin_effect REAL,
    runner_up_phi REAL,
    runner_up_partition_json TEXT,
    tied_json TEXT NOT NULL DEFAULT '[]',
    partition_score REAL,
    partition_margin REAL,
    partition_json TEXT NOT NULL DEFAULT '{}',
    big_phi REAL,
    big_phi_scope TEXT CHECK (big_phi_scope IN ('ces_complete','upper_bound','not_computed','not_defined_3_0')),
    sum_phi_distinctions REAL,
    sum_phi_relations REAL,
    n_distinctions INTEGER,
    n_relations INTEGER,
    coverage_visited INTEGER NOT NULL CHECK (coverage_visited >= 0),
    coverage_total INTEGER NOT NULL CHECK (coverage_total >= 0),
    coverage_transitions INTEGER NOT NULL CHECK (coverage_transitions >= 0),
    coverage_definition TEXT NOT NULL CHECK (coverage_definition IN ('binary_matrix','tpm_support','posterior_support')),
    coverage_denominator TEXT NOT NULL,
    reasons_json TEXT NOT NULL DEFAULT '[]',
    seconds REAL NOT NULL CHECK (seconds >= 0),
    peak_rss_mb REAL,
    tpm_sha256 TEXT,
    created_at TEXT NOT NULL,
    PRIMARY KEY (run_id, cycle, scale, formalism, tpm_regime, state_index, mip_search, workers),
    CHECK (layer = 'features' AND n_nodes = 0 AND n_features > 0
        OR layer = 'nodes' AND n_features = 0 AND n_nodes > 0),
    CHECK (status != 'ok' OR phi IS NOT NULL),
    CHECK (status = 'ok' OR phi IS NULL),
    CHECK (formalism != 'IIT_3_0' OR big_phi IS NULL),
    CHECK (formalism != 'IIT_3_0' OR unit = 'bits'),
    CHECK (formalism = 'IIT_3_0' OR unit = 'ibits'),
    CHECK (formalism != 'IIT_3_0' OR big_phi_scope = 'not_defined_3_0'),
    CHECK (formalism != 'IIT_4_0_2026' OR status != 'ok'
        OR (signed_phi IS NOT NULL AND ii IS NOT NULL AND phi IS NOT NULL
            AND abs(phi - min(max(signed_phi, 0.0), ii)) < 1e-12)),
    CHECK (formalism != 'IIT_4_0_2023' OR status != 'ok'
        OR (signed_phi IS NOT NULL AND phi IS NOT NULL
            AND abs(phi - max(signed_phi, 0.0)) < 1e-12)),
    CHECK (mip_search != 'UPPER_BOUND' OR partition_margin IS NULL),
    CHECK (status != 'ok' OR tpm_sha256 IS NOT NULL),
    CHECK (coverage_total = 0 OR coverage_visited <= coverage_total),
    CHECK (big_phi_scope IS NULL OR big_phi_scope != 'ces_complete' OR big_phi IS NOT NULL),
    CHECK (big_phi_scope IS NULL OR big_phi_scope != 'not_computed' OR big_phi IS NULL),
    CHECK (big_phi_scope IS NULL OR big_phi_scope != 'not_defined_3_0' OR big_phi IS NULL)
);
CREATE INDEX idx_dodecatiad_iit_lookup
    ON dodecatiad_iit_cycles(scale, formalism, tpm_regime, status, cycle);
CREATE INDEX idx_dodecatiad_iit_zero
    ON dodecatiad_iit_cycles(scale, formalism, cycle)
    WHERE phi = 0;
```

Mapeamento dos campos pedidos:

- `signed_phi` → coluna `signed_phi` (valor cru antes do clamp; no 2026, após `_cap_one`, é o valor capado, mas pode continuar negativo).
- `ii(s)` → coluna `ii`; `i_spec_json`/`i_diff_json` guardam os quatro valores por direção.
- `state_margins` → `state_margins_json` (`{"CAUSE":..., "EFFECT":...}`) + `margin_cause`/`margin_effect` para consulta.
- `runner_up` → `runner_up_phi` + `runner_up_partition_json`.
- `tied` → `tied_json` (array de `"partition"`, `"cause_state"`, `"effect_state"`).
- `partition_score` → coluna `partition_score` (φ normalizado antes do cap).
- `partition_margin` → coluna `partition_margin` (NULL em `UPPER_BOUND`, por contrato).
- `reasons` → `reasons_json`.
- `coverage` com denominador → `coverage_visited`, `coverage_total` (denominador), `coverage_transitions`, `coverage_definition`, `coverage_denominator` (texto explícito, ex. `2^n_nodes`, `n_states`).
- `mip_search` → `mip_search`.
- `shortcircuit_sia` → `shortcircuit_sia` (0/1).
- `layer` → `layer` + `n_features`/`n_nodes`, com CHECK de exclusividade.
- `w_version`/`rank_w` → colunas diretas (null fora de q19).
- `tpm_sha256` → coluna direta (obrigatória em `ok`).

Invariantes derivadas do PyPhi 2.0:

- 2026: `_cap_one` faz `capped_signed = min(signed_phi, ii)`, depois `phi = positive_part(capped_signed) = max(0, capped_signed)`. Logo `phi = max(0, min(signed_phi, ii))`. O `signed_phi` persistido é o valor capado (pode ser negativo).
- 2023: não há cap de `ii`; `phi = positive_part(signed_phi) = max(0, signed_phi)`.
- 3.0: `big_phi` não existe; `unit='bits'`; `big_phi_scope='not_defined_3_0'`; `big_phi` NULL.
- `UPPER_BOUND`: `partition_margin` é `None` no PyPhi (busca não exaustiva); o CHECK força NULL para não apresentar como exato.
- `phi` é NULL quando `status != 'ok'`; nunca 0 silencioso para timeout/error.

### 3.5 Proposto — bloco `metrics.json`

Forma exata do novo objeto (exemplo de esqueleto; campos `null` = não observados no extrato, não medição):

```json
{
  "domain": {
    "dodecatiad_iit": {
      "schema_version": "omnimind-dodecatiad-iit/v1",
      "record_count": 0,
      "last": {
        "run_id": "run-id",
        "cycle": 0,
        "ts": 0.0,
        "scale": "d12",
        "formalism": "IIT_4_0_2026",
        "formalism_version": "2.0.0rc5.dev74+ga01f8e9e",
        "tpm_regime": "interventional",
        "unit": "ibits",
        "layer": "nodes",
        "n_features": 0,
        "n_nodes": 5,
        "w_version": null,
        "rank_w": null,
        "mip_search": "EXACT",
        "shortcircuit_sia": true,
        "workers": 1,
        "budget_s": 600.0,
        "status": "ok",
        "phi": 0.0,
        "signed_phi": -0.033067,
        "cause_phi_signed": null,
        "effect_phi_signed": null,
        "ii": 0.191802,
        "i_spec": {"CAUSE": null, "EFFECT": null},
        "i_diff": {"CAUSE": null, "EFFECT": null},
        "state_margins": {"CAUSE": 0.018845, "EFFECT": 0.414114},
        "runner_up_phi": null,
        "runner_up_partition": null,
        "tied": [],
        "partition_score": 0.0,
        "partition_margin": 0.0,
        "partition": {
          "repr": "{n0} | {n1,n2,n3,n4}",
          "n_parts": 2,
          "connections_cut": 4
        },
        "big_phi": 1.554217,
        "big_phi_scope": "ces_complete",
        "sum_phi_distinctions": 0.867711,
        "sum_phi_relations": 0.686506,
        "n_distinctions": 6,
        "n_relations": 18,
        "coverage": {
          "visited": 16,
          "total": 32,
          "transitions": 15,
          "definition": "tpm_support",
          "denominator": "2^n_nodes"
        },
        "reasons": [],
        "seconds": 0.0,
        "peak_rss_mb": null,
        "tpm_sha256": "..."
      },
      "aggregate": {
        "records": 0,
        "ok": 0,
        "timeout": 0,
        "error": 0,
        "null_sia": 0,
        "phi_min": null,
        "phi_max": null,
        "phi_mean": null
      }
    }
  }
}
```

Notas:

- Os valores `phi=0`, `signed_phi=-0.033067`, `ii=0.191802`, margens `0.018845/0.414114`, `partition_score=0`, `big_phi=1.554217`, 6 distinções/18 relações vêm da auditoria (3.5.2/3.5.3/9.1.7) para DemoSpins baseline 2026. `cause_phi_signed`/`effect_phi_signed`, `i_spec`, `i_diff`, `runner_up`, `partition.repr` e `tpm_sha256` **não** estão no extrato da auditoria; por isso `null`/placeholder. Não preencher com valores inventados.
- `coverage.total` é o denominador; `coverage.denominator` explicita o que ele significa. Para `layer='nodes'` com 5 nós, `total=32` para cobertura de matriz binária; para suporte de TPM, o denominador seria o número de estados do TPM (também 32 no exemplo), mas a `definition` deve ser uma das três permitidas.
- `partition_score` é φ normalizado antes do cap; `phi` é depois do cap e do `positive_part`. Um `partition_score>0` com `phi=0` é possível (teto ii); `partition_score=0` com `signed_phi<0` é redutibilidade.
- `big_phi_scope` é obrigatório por caso: `ces_complete`, `upper_bound`, `not_computed`, `not_defined_3_0`.

### 3.6 Verificação do DDL em scratch

Teste executado em `/root/.hermes/cache/scratch/dodecatiad_iit_schema_test3.sqlite` (SQLite real, não no repositório):

- Aceitos: 2026 zero com cap (`phi=0`, `signed_phi=-0.033067`, `ii=0.191802`); 2026 `big_phi_scope='not_computed'` com `big_phi=NULL`; 2026 com `ii` abaixo do `signed_phi` (`phi=0.2`, `signed_phi=0.5`, `ii=0.2`); 2023 `bits` com `big_phi=NULL`/`not_defined_3_0`; 2023 com `signed_phi<0` e `phi=0`.
- Rejeitados: `timeout` com `phi` não nulo; 2026 com `phi` fora do cap; 2026 com `phi` positivo quando `signed_phi` negativo; `UPPER_BOUND` com `partition_margin` não nulo; 3.0 com `big_phi` não nulo; `layer='nodes'` com `n_nodes=0`; 2026 `ok` sem `ii`; `coverage_visited > coverage_total`.
- O caso “2026 not_computed” na primeira versão do teste falhou por chave primária duplicada (mesmo `run_id/cycle/...`), não por constraint; na versão com `cycle=2` aceitou. Isso é artefato do teste, não do DDL.
- SQLite pode reportar no texto do erro o primeiro disjunto do `CHECK` (ex.: “formalism != 'IIT_4_0_2026' OR status != 'ok'”), mas a rejeição é pela expressão do cap. Não usar o texto do erro como diagnóstico sem inspecionar a linha.

---

## 4. Patches/assinaturas (proposta, não aplicada)

> Limite: a crate Rust não chama PyPhi. O oráculo Python calcula o SIA do PyPhi 2.0; o Rust valida as invariantes e persiste. Se o eixo exigir cálculo nativo de φₛ, isso é o módulo B planejado (`lib.rs:13–14`), fora do escopo desta proposta. Não misturar os dois caminhos no mesmo `phi`.

### 4.1 Rust — `crates/omnimind-iit/src/iit4.rs` (novo módulo)

```rust
//! IIT 4.0 diagnostic record: schema, invariants and persistence.
//! This module does NOT compute PyPhi phi_s. It validates/persists records
//! produced by the Python oracle (pyphi.formalism.iit4::SystemIrreducibilityAnalysis).

use std::collections::BTreeMap;

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::service::ServiceError;

pub const IIT4_SCHEMA_VERSION: &str = "omnimind-dodecatiad-iit/v1";
pub const CAP_TOL: f64 = 1e-12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Layer {
    Features,
    Nodes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MipSearch {
    Exact,
    UpperBound,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Ok,
    Timeout,
    Error,
    NullSia,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoverageDefinition {
    BinaryMatrix,
    TpmSupport,
    PosteriorSupport,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Coverage {
    pub visited: u64,
    pub total: u64,
    pub transitions: u64,
    pub definition: CoverageDefinition,
    /// Explicit denominator label, e.g. "2^n_nodes" or "n_states".
    pub denominator: String,
}

impl Coverage {
    pub fn fraction(&self) -> Option<f64> {
        if self.total == 0 {
            None
        } else {
            Some(self.visited as f64 / self.total as f64)
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartitionInfo {
    pub repr: String,
    pub n_parts: usize,
    pub connections_cut: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Iit4Record {
    pub run_id: String,
    pub cycle: u64,
    pub ts: f64,
    pub scale: String, // d12|d13|d15|d27|q19
    pub formalism: String, // IIT_3_0|IIT_4_0_2023|IIT_4_0_2026
    pub formalism_version: String,
    pub tpm_regime: String, // interventional|observational
    pub unit: String, // bits|ibits
    pub layer: Layer,
    pub n_features: usize,
    pub n_nodes: usize,
    pub state_index: u64,
    pub state_json: String,
    pub w_version: Option<String>,
    pub rank_w: Option<usize>,
    pub mip_search: MipSearch,
    pub shortcircuit_sia: bool,
    pub workers: usize,
    pub budget_s: f64,
    pub status: Status,
    pub phi: Option<f64>,
    pub signed_phi: Option<f64>,
    pub cause_phi_signed: Option<f64>,
    pub effect_phi_signed: Option<f64>,
    pub ii: Option<f64>,
    pub i_spec: BTreeMap<String, Option<f64>>, // CAUSE/EFFECT
    pub i_diff: BTreeMap<String, Option<f64>>,
    pub state_margins: BTreeMap<String, Option<f64>>,
    pub runner_up_phi: Option<f64>,
    pub runner_up_partition: Option<PartitionInfo>,
    pub tied: Vec<String>,
    pub partition_score: Option<f64>,
    pub partition_margin: Option<f64>,
    pub partition: Option<PartitionInfo>,
    pub big_phi: Option<f64>,
    pub big_phi_scope: Option<String>,
    pub sum_phi_distinctions: Option<f64>,
    pub sum_phi_relations: Option<f64>,
    pub n_distinctions: Option<u64>,
    pub n_relations: Option<u64>,
    pub coverage: Coverage,
    pub reasons: Vec<String>,
    pub seconds: f64,
    pub peak_rss_mb: Option<f64>,
    pub tpm_sha256: Option<String>,
    pub created_at: String,
}

/// Eq. 19-20: signed integration is min(cause, effect); the report applies |·|+.
pub fn signed_phi(cause_phi: f64, effect_phi: f64) -> f64 {
    cause_phi.min(effect_phi)
}

/// Eq. 23 (2026): phi_s = min{phi_c, phi_e, ii(s)} on the signed value.
pub fn apply_ii_cap(signed_phi: f64, ii: f64) -> f64 {
    signed_phi.min(ii)
}

/// positive_part(x) = max(0, x), PyPhi utils.positive_part.
pub fn reported_phi(signed_phi_capped: f64) -> f64 {
    signed_phi_capped.max(0.0)
}

/// Returns (phi, signed_phi_after_cap, capped_signed) for IIT 4.0 2026.
pub fn iit4_phi_2026(cause_phi: f64, effect_phi: f64, ii: f64) -> (f64, f64, f64) {
    let sp = signed_phi(cause_phi, effect_phi);
    let capped = apply_ii_cap(sp, ii);
    (reported_phi(capped), capped, capped)
}

/// IIT 4.0 2023: no ii cap; phi = positive_part(signed_phi).
pub fn iit4_phi_2023(cause_phi: f64, effect_phi: f64) -> (f64, f64) {
    let sp = signed_phi(cause_phi, effect_phi);
    (reported_phi(sp), sp)
}

impl Iit4Record {
    pub fn validate(&self) -> Result<(), String> {
        if self.status == Status::Ok {
            if self.phi.is_none() {
                return Err("status=ok sem phi".into());
            }
            if self.tpm_sha256.is_none() {
                return Err("status=ok sem tpm_sha256".into());
            }
        } else if self.phi.is_some() {
            return Err("status != ok com phi non-null".into());
        }

        let is_features = matches!(self.layer, Layer::Features);
        let is_nodes = matches!(self.layer, Layer::Nodes);
        if is_features && (self.n_nodes != 0 || self.n_features == 0) {
            return Err("layer=features exige n_nodes=0 e n_features>0".into());
        }
        if is_nodes && (self.n_features != 0 || self.n_nodes == 0) {
            return Err("layer=nodes exige n_features=0 e n_nodes>0".into());
        }

        if self.formalism == "IIT_3_0" {
            if self.big_phi.is_some() {
                return Err("IIT_3_0 nao define big_phi".into());
            }
            if self.unit != "bits" {
                return Err("IIT_3_0 unit deve ser bits".into());
            }
            if self.big_phi_scope.as_deref() != Some("not_defined_3_0") {
                return Err("IIT_3_0 big_phi_scope deve ser not_defined_3_0".into());
            }
        } else {
            if self.unit != "ibits" {
                return Err("IIT_4_x unit deve ser ibits".into());
            }
        }

        if self.formalism == "IIT_4_0_2026" && self.status == Status::Ok {
            let sp = self.signed_phi.ok_or("2026 ok sem signed_phi")?;
            let ii = self.ii.ok_or("2026 ok sem ii")?;
            let phi = self.phi.ok_or("2026 ok sem phi")?;
            let expected = (sp.min(ii)).max(0.0);
            if (phi - expected).abs() > CAP_TOL {
                return Err(format!("2026 phi fora do cap: phi={phi}, expected={expected}"));
            }
        }
        if self.formalism == "IIT_4_0_2023" && self.status == Status::Ok {
            let sp = self.signed_phi.ok_or("2023 ok sem signed_phi")?;
            let phi = self.phi.ok_or("2023 ok sem phi")?;
            let expected = sp.max(0.0);
            if (phi - expected).abs() > CAP_TOL {
                return Err(format!("2023 phi fora do positive_part: phi={phi}, expected={expected}"));
            }
        }

        if self.mip_search == MipSearch::UpperBound && self.partition_margin.is_some() {
            return Err("UPPER_BOUND deve ter partition_margin=NULL".into());
        }
        if self.coverage.total != 0 && self.coverage.visited > self.coverage.total {
            return Err("coverage.visited > coverage.total".into());
        }
        Ok(())
    }
}

pub const IIT4_DDL: &str = "
CREATE TABLE IF NOT EXISTS dodecatiad_iit_cycles (
    run_id TEXT NOT NULL,
    cycle INTEGER NOT NULL,
    ts REAL NOT NULL,
    scale TEXT NOT NULL CHECK (scale IN ('d12','d13','d15','d27','q19')),
    formalism TEXT NOT NULL CHECK (formalism IN ('IIT_3_0','IIT_4_0_2023','IIT_4_0_2026')),
    formalism_version TEXT NOT NULL,
    tpm_regime TEXT NOT NULL CHECK (tpm_regime IN ('interventional','observational')),
    unit TEXT NOT NULL CHECK (unit IN ('bits','ibits')),
    layer TEXT NOT NULL CHECK (layer IN ('features','nodes')),
    n_features INTEGER NOT NULL CHECK (n_features >= 0),
    n_nodes INTEGER NOT NULL CHECK (n_nodes >= 0),
    state_index INTEGER NOT NULL,
    state_json TEXT NOT NULL,
    w_version TEXT,
    rank_w INTEGER,
    mip_search TEXT NOT NULL CHECK (mip_search IN ('EXACT','UPPER_BOUND')),
    shortcircuit_sia INTEGER NOT NULL CHECK (shortcircuit_sia IN (0,1)),
    workers INTEGER NOT NULL CHECK (workers > 0),
    budget_s REAL NOT NULL CHECK (budget_s > 0),
    status TEXT NOT NULL CHECK (status IN ('ok','timeout','error','null_sia')),
    phi REAL,
    signed_phi REAL,
    cause_phi_signed REAL,
    effect_phi_signed REAL,
    ii REAL,
    i_spec_json TEXT NOT NULL DEFAULT '{}',
    i_diff_json TEXT NOT NULL DEFAULT '{}',
    state_margins_json TEXT NOT NULL DEFAULT '{}',
    margin_cause REAL,
    margin_effect REAL,
    runner_up_phi REAL,
    runner_up_partition_json TEXT,
    tied_json TEXT NOT NULL DEFAULT '[]',
    partition_score REAL,
    partition_margin REAL,
    partition_json TEXT NOT NULL DEFAULT '{}',
    big_phi REAL,
    big_phi_scope TEXT CHECK (big_phi_scope IN ('ces_complete','upper_bound','not_computed','not_defined_3_0')),
    sum_phi_distinctions REAL,
    sum_phi_relations REAL,
    n_distinctions INTEGER,
    n_relations INTEGER,
    coverage_visited INTEGER NOT NULL CHECK (coverage_visited >= 0),
    coverage_total INTEGER NOT NULL CHECK (coverage_total >= 0),
    coverage_transitions INTEGER NOT NULL CHECK (coverage_transitions >= 0),
    coverage_definition TEXT NOT NULL CHECK (coverage_definition IN ('binary_matrix','tpm_support','posterior_support')),
    coverage_denominator TEXT NOT NULL,
    reasons_json TEXT NOT NULL DEFAULT '[]',
    seconds REAL NOT NULL CHECK (seconds >= 0),
    peak_rss_mb REAL,
    tpm_sha256 TEXT,
    created_at TEXT NOT NULL,
    PRIMARY KEY (run_id, cycle, scale, formalism, tpm_regime, state_index, mip_search, workers),
    CHECK (layer = 'features' AND n_nodes = 0 AND n_features > 0
        OR layer = 'nodes' AND n_features = 0 AND n_nodes > 0),
    CHECK (status != 'ok' OR phi IS NOT NULL),
    CHECK (status = 'ok' OR phi IS NULL),
    CHECK (formalism != 'IIT_3_0' OR big_phi IS NULL),
    CHECK (formalism != 'IIT_3_0' OR unit = 'bits'),
    CHECK (formalism = 'IIT_3_0' OR unit = 'ibits'),
    CHECK (formalism != 'IIT_3_0' OR big_phi_scope = 'not_defined_3_0'),
    CHECK (formalism != 'IIT_4_0_2026' OR status != 'ok'
        OR (signed_phi IS NOT NULL AND ii IS NOT NULL AND phi IS NOT NULL
            AND abs(phi - min(max(signed_phi, 0.0), ii)) < 1e-12)),
    CHECK (formalism != 'IIT_4_0_2023' OR status != 'ok'
        OR (signed_phi IS NOT NULL AND phi IS NOT NULL
            AND abs(phi - max(signed_phi, 0.0)) < 1e-12)),
    CHECK (mip_search != 'UPPER_BOUND' OR partition_margin IS NULL),
    CHECK (status != 'ok' OR tpm_sha256 IS NOT NULL),
    CHECK (coverage_total = 0 OR coverage_visited <= coverage_total),
    CHECK (big_phi_scope IS NULL OR big_phi_scope != 'ces_complete' OR big_phi IS NOT NULL),
    CHECK (big_phi_scope IS NULL OR big_phi_scope != 'not_computed' OR big_phi IS NULL),
    CHECK (big_phi_scope IS NULL OR big_phi_scope != 'not_defined_3_0' OR big_phi IS NULL)
);
CREATE INDEX IF NOT EXISTS idx_dodecatiad_iit_lookup
    ON dodecatiad_iit_cycles(scale, formalism, tpm_regime, status, cycle);
CREATE INDEX IF NOT EXISTS idx_dodecatiad_iit_zero
    ON dodecatiad_iit_cycles(scale, formalism, cycle)
    WHERE phi = 0;
";

/// Persist one validated record. The caller must already have run `IIT4_DDL`.
pub fn store_iit4_cycle(
    conn: &Connection,
    rec: &Iit4Record,
) -> Result<(), ServiceError> {
    rec.validate().map_err(|e| ServiceError::Usage(e))?;
    conn.execute(
        "INSERT OR REPLACE INTO dodecatiad_iit_cycles (
            run_id, cycle, ts, scale, formalism, formalism_version, tpm_regime,
            unit, layer, n_features, n_nodes, state_index, state_json, w_version,
            rank_w, mip_search, shortcircuit_sia, workers, budget_s, status, phi,
            signed_phi, cause_phi_signed, effect_phi_signed, ii, i_spec_json,
            i_diff_json, state_margins_json, margin_cause, margin_effect,
            runner_up_phi, runner_up_partition_json, tied_json, partition_score,
            partition_margin, partition_json, big_phi, big_phi_scope,
            sum_phi_distinctions, sum_phi_relations, n_distinctions, n_relations,
            coverage_visited, coverage_total, coverage_transitions,
            coverage_definition, coverage_denominator, reasons_json, seconds,
            peak_rss_mb, tpm_sha256, created_at
        ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,
            ?19,?20,?21,?22,?23,?24,?25,?26,?27,?28,?29,?30,?31,?32,?33,?34,?35,
            ?36,?37,?38,?39,?40,?41,?42,?43,?44,?45,?46,?47,?48,?49,?50,?51,?52)",
        params![
            rec.run_id, rec.cycle as i64, rec.ts, rec.scale, rec.formalism,
            rec.formalism_version, rec.tpm_regime, rec.unit,
            match rec.layer { Layer::Features => "features", Layer::Nodes => "nodes" },
            rec.n_features as i64, rec.n_nodes as i64, rec.state_index as i64,
            rec.state_json, rec.w_version, rec.rank_w.map(|v| v as i64),
            match rec.mip_search { MipSearch::Exact => "EXACT", MipSearch::UpperBound => "UPPER_BOUND" },
            rec.shortcircuit_sia as i64, rec.workers as i64, rec.budget_s,
            match rec.status { Status::Ok => "ok", Status::Timeout => "timeout",
                             Status::Error => "error", Status::NullSia => "null_sia" },
            rec.phi, rec.signed_phi, rec.cause_phi_signed, rec.effect_phi_signed,
            rec.ii, serde_json::to_string(&rec.i_spec).unwrap_or_else(|_| "{}".into()),
            serde_json::to_string(&rec.i_diff).unwrap_or_else(|_| "{}".into()),
            serde_json::to_string(&rec.state_margins).unwrap_or_else(|_| "{}".into()),
            rec.state_margins.get("CAUSE").and_then(|v| *v),
            rec.state_margins.get("EFFECT").and_then(|v| *v),
            rec.runner_up_phi,
            rec.runner_up_partition.as_ref().map(|p| serde_json::to_string(p).unwrap_or_else(|_| "{}".into())),
            serde_json::to_string(&rec.tied).unwrap_or_else(|_| "[]".into()),
            rec.partition_score, rec.partition_margin,
            rec.partition.as_ref().map(|p| serde_json::to_string(p).unwrap_or_else(|_| "{}".into())),
            rec.big_phi, rec.big_phi_scope, rec.sum_phi_distinctions,
            rec.sum_phi_relations, rec.n_distinctions, rec.n_relations,
            rec.coverage.visited, rec.coverage.total, rec.coverage.transitions,
            match rec.coverage.definition {
                CoverageDefinition::BinaryMatrix => "binary_matrix",
                CoverageDefinition::TpmSupport => "tpm_support",
                CoverageDefinition::PosteriorSupport => "posterior_support",
            },
            rec.coverage.denominator,
            serde_json::to_string(&rec.reasons).unwrap_or_else(|_| "[]".into()),
            rec.seconds, rec.peak_rss_mb, rec.tpm_sha256, rec.created_at,
        ],
    )?;
    Ok(())
}
```

Patch em `crates/omnimind-iit/src/lib.rs`:

```rust
pub mod gaussian_phi;
pub mod iit4;          // novo
pub mod service;
pub mod snapshot;
pub mod snapshot_impl;
pub mod telemetry;

pub use iit4::{
    apply_ii_cap, iit4_phi_2023, iit4_phi_2026, reported_phi, signed_phi, store_iit4_cycle,
    Coverage, CoverageDefinition, Iit4Record, Layer, MipSearch, PartitionInfo, Status,
    IIT4_DDL, IIT4_SCHEMA_VERSION,
};
```

Patch em `crates/omnimind-iit/src/service.rs` (contexto existente):

```rust
// após SCHEMA_SQL existente
const SCHEMA_SQL_IIT4: &str = include_str!("iit4_ddl.sql"); // ou concatenar IIT4_DDL
const TABLES: &[&str] = &[
    "service_runs",
    "service_metrics",
    "service_state",
    "iit_cycles",
    "dodecatiad_iit_cycles", // novo
];
```

Alternativa mais simples: definir `IIT4_DDL` como `const` e executar `conn.execute_batch(IIT4_DDL)` em `init_db`, além de adicionar a tabela a `TABLES`. **Não** alterar o significado de `iit_cycles` (Φ* gaussiano). Se um novo comando/entry point for necessário, proponho `--iit4-record-json` ou um subcomando `iit4`; não reutilizar `run_cycle` para φₛ sem distinguir as métricas.

### 4.3 Python — `scripts/iit4_diag.py` (novo módulo)

```python
from __future__ import annotations

import hashlib
import json
import math
from dataclasses import dataclass, field
from typing import Any, Literal

import numpy as np

Layer = Literal["features", "nodes"]
Status = Literal["ok", "timeout", "error", "null_sia"]
MipSearch = Literal["EXACT", "UPPER_BOUND"]
CoverageDefinition = Literal["binary_matrix", "tpm_support", "posterior_support"]


@dataclass(frozen=True)
class Coverage:
    visited: int
    total: int
    transitions: int
    definition: CoverageDefinition
    denominator: str

    @property
    def fraction(self) -> float | None:
        return None if self.total == 0 else self.visited / self.total


@dataclass(frozen=True)
class PartitionInfo:
    repr: str
    n_parts: int
    connections_cut: int


@dataclass
class Iit4Record:
    run_id: str
    cycle: int
    ts: float
    scale: str
    formalism: str
    formalism_version: str
    tpm_regime: str
    unit: str
    layer: Layer
    n_features: int
    n_nodes: int
    state_index: int
    state: list[int]
    w_version: str | None = None
    rank_w: int | None = None
    mip_search: MipSearch = "EXACT"
    shortcircuit_sia: bool = True
    workers: int = 1
    budget_s: float = 600.0
    status: Status = "ok"
    phi: float | None = None
    signed_phi: float | None = None
    cause_phi_signed: float | None = None
    effect_phi_signed: float | None = None
    ii: float | None = None
    i_spec: dict[str, float | None] = field(default_factory=lambda: {"CAUSE": None, "EFFECT": None})
    i_diff: dict[str, float | None] = field(default_factory=lambda: {"CAUSE": None, "EFFECT": None})
    state_margins: dict[str, float | None] = field(default_factory=lambda: {"CAUSE": None, "EFFECT": None})
    runner_up_phi: float | None = None
    runner_up_partition: PartitionInfo | None = None
    tied: list[str] = field(default_factory=list)
    partition_score: float | None = None
    partition_margin: float | None = None
    partition: PartitionInfo | None = None
    big_phi: float | None = None
    big_phi_scope: str | None = None
    sum_phi_distinctions: float | None = None
    sum_phi_relations: float | None = None
    n_distinctions: int | None = None
    n_relations: int | None = None
    coverage: Coverage | None = None
    reasons: list[str] = field(default_factory=list)
    seconds: float = 0.0
    peak_rss_mb: float | None = None
    tpm_sha256: str | None = None
    created_at: str = ""


def _direction_key(d: Any) -> str:
    # PyPhi Direction is an enum; be tolerant of str/enum.
    return str(getattr(d, "name", d)).lower()


def _f(x: Any) -> float | None:
    if x is None:
        return None
    try:
        v = float(x)
    except (TypeError, ValueError):
        return None
    return v if math.isfinite(v) else None


def _partition_info(partition: Any) -> PartitionInfo | None:
    if partition is None:
        return None
    n_parts = len(partition) if hasattr(partition, "__len__") else -1
    cut_fn = getattr(partition, "num_connections_cut", None)
    connections_cut = int(cut_fn()) if callable(cut_fn) else -1
    return PartitionInfo(repr=str(partition), n_parts=n_parts, connections_cut=connections_cut)


def extract_sia_record(
    sia: Any,
    *,
    run_id: str,
    cycle: int,
    ts: float,
    scale: str,
    formalism: str,
    formalism_version: str,
    tpm_regime: str,
    unit: str,
    layer: Layer,
    n_features: int,
    n_nodes: int,
    state_index: int,
    state: list[int],
    w_version: str | None = None,
    rank_w: int | None = None,
    mip_search: MipSearch = "EXACT",
    shortcircuit_sia: bool = True,
    workers: int = 1,
    budget_s: float = 600.0,
    status: Status = "ok",
    seconds: float = 0.0,
    peak_rss_mb: float | None = None,
    tpm_sha256: str | None = None,
    created_at: str = "",
    coverage: Coverage | None = None,
) -> Iit4Record:
    """Build the full diagnostic record from a PyPhi 2.0 SystemIrreducibilityAnalysis.

    Attribute names were introspected on PyPhi 2.0.0rc5.dev74+ga01f8e9e:
    signed_phi, phi, normalized_phi, partition_score, partition_margin,
    runner_up, state_margins, tied_selections, intrinsic_information,
    intrinsic_specification, intrinsic_differentiation, cause/effect.signed_phi,
    partition (num_connections_cut/len).
    """
    cause = getattr(sia, "cause", None)
    effect = getattr(sia, "effect", None)
    runner_up = getattr(sia, "runner_up", None)
    margins_raw = getattr(sia, "state_margins", {}) or {}

    i_spec_raw = getattr(sia, "intrinsic_specification", {}) or {}
    i_diff_raw = getattr(sia, "intrinsic_differentiation", {}) or {}

    rec = Iit4Record(
        run_id=run_id,
        cycle=cycle,
        ts=ts,
        scale=scale,
        formalism=formalism,
        formalism_version=formalism_version,
        tpm_regime=tpm_regime,
        unit=unit,
        layer=layer,
        n_features=n_features,
        n_nodes=n_nodes,
        state_index=state_index,
        state=list(state),
        w_version=w_version,
        rank_w=rank_w,
        mip_search=mip_search,
        shortcircuit_sia=shortcircuit_sia,
        workers=workers,
        budget_s=budget_s,
        status=status,
        phi=_f(getattr(sia, "phi", None)),
        signed_phi=_f(getattr(sia, "signed_phi", None)),
        cause_phi_signed=_f(getattr(cause, "signed_phi", None)) if cause is not None else None,
        effect_phi_signed=_f(getattr(effect, "signed_phi", None)) if effect is not None else None,
        ii=_f(getattr(sia, "intrinsic_information", None)),
        i_spec={_direction_key(k): _f(v) for k, v in i_spec_raw.items()},
        i_diff={_direction_key(k): _f(v) for k, v in i_diff_raw.items()},
        state_margins={_direction_key(k): _f(v) for k, v in margins_raw.items()},
        runner_up_phi=_f(getattr(runner_up, "phi", None)) if runner_up is not None else None,
        runner_up_partition=_partition_info(getattr(runner_up, "partition", None)),
        tied=list(getattr(sia, "tied_selections", ()) or ()),
        partition_score=_f(getattr(sia, "partition_score", None)),
        partition_margin=_f(getattr(sia, "partition_margin", None)),
        partition=_partition_info(getattr(sia, "partition", None)),
        reasons=[str(r) for r in (getattr(sia, "reasons", None) or [])],
        seconds=seconds,
        peak_rss_mb=peak_rss_mb,
        tpm_sha256=tpm_sha256,
        created_at=created_at,
        coverage=coverage,
    )
    # big_phi/sum/counts are filled by the caller from the CES/analysis, not from the SIA.
    return rec


def coverage_from_bits(bits: np.ndarray, definition: CoverageDefinition = "binary_matrix") -> Coverage:
    """Cobertura da matriz binária alinhada (não é suporte de TPM)."""
    bits = np.asarray(bits, dtype=np.int64)
    if bits.ndim != 2:
        raise ValueError("bits must be 2D (time, nodes)")
    n = bits.shape[1]
    states = np.zeros(len(bits), dtype=np.int64)
    for col in range(n):
        states = (states << 1) | bits[:, col]
    visited = int(len(np.unique(states)))
    total = 1 << n
    return Coverage(
        visited=visited,
        total=total,
        transitions=max(0, len(bits) - 1),
        definition=definition,
        denominator=f"2^{n}",
    )


def tpm_sha256(tpm: np.ndarray) -> str:
    """Hash canônico do TPM float64 C-order, sem normalização.

    A canonização (dtype, order, shape, ausência de NaN) deve ser congelada no
    contrato; esta é a implementação proposta.
    """
    arr = np.ascontiguousarray(tpm, dtype=np.float64)
    if not np.all(np.isfinite(arr)):
        raise ValueError("TPM contains non-finite values")
    return hashlib.sha256(arr.tobytes()).hexdigest()


def schema_validate(rec: Iit4Record) -> list[str]:
    """Mirror of the SQL CHECK constraints; returns human-readable errors."""
    errs: list[str] = []
    if rec.status == "ok":
        if rec.phi is None:
            errs.append("status=ok sem phi")
        if rec.tpm_sha256 is None:
            errs.append("status=ok sem tpm_sha256")
    elif rec.phi is not None:
        errs.append("status != ok com phi non-null")

    if rec.layer == "features" and (rec.n_nodes != 0 or rec.n_features == 0):
        errs.append("layer=features exige n_nodes=0 e n_features>0")
    if rec.layer == "nodes" and (rec.n_features != 0 or rec.n_nodes == 0):
        errs.append("layer=nodes exige n_features=0 e n_nodes>0")

    if rec.formalism == "IIT_3_0":
        if rec.big_phi is not None:
            errs.append("IIT_3_0 nao define big_phi")
        if rec.unit != "bits":
            errs.append("IIT_3_0 unit deve ser bits")
        if rec.big_phi_scope != "not_defined_3_0":
            errs.append("IIT_3_0 big_phi_scope deve ser not_defined_3_0")
    elif rec.unit != "ibits":
        errs.append("IIT_4_x unit deve ser ibits")

    if rec.formalism == "IIT_4_0_2026" and rec.status == "ok":
        if rec.signed_phi is None or rec.ii is None or rec.phi is None:
            errs.append("2026 ok exige signed_phi/ii/phi")
        else:
            expected = max(0.0, min(rec.signed_phi, rec.ii))
            if abs(rec.phi - expected) > 1e-12:
                errs.append(f"2026 phi fora do cap: phi={rec.phi}, expected={expected}")
    if rec.formalism == "IIT_4_0_2023" and rec.status == "ok":
        if rec.signed_phi is None or rec.phi is None:
            errs.append("2023 ok exige signed_phi/phi")
        else:
            expected = max(0.0, rec.signed_phi)
            if abs(rec.phi - expected) > 1e-12:
                errs.append(f"2023 phi fora do positive_part: phi={rec.phi}, expected={expected}")

    if rec.mip_search == "UPPER_BOUND" and rec.partition_margin is not None:
        errs.append("UPPER_BOUND deve ter partition_margin=NULL")
    if rec.coverage is not None and rec.coverage.total != 0 and rec.coverage.visited > rec.coverage.total:
        errs.append("coverage.visited > coverage.total")
    if rec.big_phi_scope == "ces_complete" and rec.big_phi is None:
        errs.append("big_phi_scope=ces_complete exige big_phi")
    if rec.big_phi_scope == "not_computed" and rec.big_phi is not None:
        errs.append("big_phi_scope=not_computed exige big_phi=NULL")
    if rec.big_phi_scope == "not_defined_3_0" and rec.big_phi is not None:
        errs.append("big_phi_scope=not_defined_3_0 exige big_phi=NULL")
    return errs
```

Patch para `scripts/snn_iit4_interventional_probe_v2.py` (proposta; o arquivo atual não tem esses campos):

```python
# assinatura nova (substitui evaluate_regime(regime, adapter, seed, trials))
def evaluate_regime(
    regime: str,
    adapter: str,
    seed: int,
    trials: int,
    *,
    formalism: str = "IIT_4_0_2026",
    state: tuple[int, ...] = (1, 0, 1, 1, 0),
    mip_search: str = "EXACT",
    shortcircuit_sia: bool = True,
    tpm_regime: str = "interventional",
    coverage_definition: str = "tpm_support",
) -> dict:
    tpm, empirical_cov = build_interventional_tpm(regime, adapter, seed, trials)
    labels = (...)  # mesmo mapeamento atual
    substrate = pyphi.Substrate(tpm, node_labels=labels)
    analysis = pyphi.analyze(
        substrate, state, formalism=formalism, parallel=False, progress=False,
        mip_search=mip_search, shortcircuit_sia=shortcircuit_sia,
    )
    sia = getattr(analysis, "sia", None)
    if sia is None:
        # mantém o contrato antigo, mas marca null_sia e reasons
        return {
            "regime": regime, "adapter": adapter, "formalism": formalism,
            "tpm_regime": tpm_regime, "status": "null_sia",
            "reasons": ["no_sia"], "phi": None, "signed_phi": None, "ii": None,
            "tpm_sha256": tpm_sha256(tpm),
        }
    rec = extract_sia_record(
        sia,
        run_id="probe-v2", cycle=0, ts=time.time(), scale="snn",
        formalism=formalism, formalism_version=getattr(pyphi, "__version__", "unknown"),
        tpm_regime=tpm_regime, unit="ibits", layer="nodes", n_features=0,
        n_nodes=len(labels), state_index=0, state=list(state),
        mip_search=mip_search, shortcircuit_sia=shortcircuit_sia,
        tpm_sha256=tpm_sha256(tpm),
        coverage=Coverage(
            visited=int(empirical_cov * (2 ** len(labels))),
            total=2 ** len(labels),
            transitions=trials * (2 ** len(labels)),
            definition=coverage_definition,  # atenção: este é suporte empírico, não matriz
            denominator="2^n_nodes",
        ),
    )
    # CES/big_phi continua sendo leitura separada; não confundir com phi_s.
    return rec.__dict__ | {"phi_s": rec.phi, "big_phi": ...}
```

Observações obrigatórias do patch:

- `pyphi.analyze` não aceita `mip_search`/`shortcircuit_sia` como kwargs diretos na versão instalada (a assinatura é `analyze(substrate, state, *, subset, formalism, compute, scope, congruent, grains, parallel, progress)`). Os parâmetros devem ser injetados em `pyphi.config` ou em `formalism`/`compute` conforme o API 2.0; o trecho acima é um esboço e **não foi executado**. A forma exata deve ser validada antes de aplicar.
- `build_interventional_tpm` devolve `tpm_coverage` empirical de próximos estados (L69), não suporte do TPM. Para o contrato, use `coverage_definition="tpm_support"` apenas se a cobertura for calculada sobre o TPM/posterior; caso contrário, use `binary_matrix` sobre as amostras e diga isso.
- O TPM é `counts/16` (L67), sem smoothing/CI. O schema não resolve isso; o registro deve carregar `trials_per_state` e a política de quantização.

Patch para `scripts/iit4_mesh_offline_v2.py`:

```python
# substituir _extract_sia_structured por um extractor completo, ou reutilizar
# iit4_diag.extract_sia_record. O atual (L314-326) só devolve:
#   available, sia_phi, cut_str, partition_type, partition_parts
# e não signed_phi/ii/margins/tied/partition_score/partition_margin/reasons.

# em _run_pyphi_on_matrix (L329-458), após pyphi.analyze (L348):
sia_record = extract_sia_record(
    analysis.sia,
    run_id=..., cycle=..., ts=..., scale="mesh",
    formalism=formalism, formalism_version=getattr(pyphi, "__version__", "unknown"),
    tpm_regime="observational", unit="ibits", layer="nodes",
    n_features=0, n_nodes=len(labels), state_index=0, state=list(state),
    mip_search="EXACT",  # deve vir da config, não hardcoded
    shortcircuit_sia=True,
    tpm_sha256=tpm_sha256(posterior.mean_substrate().tpm if hasattr(...) else bits_to_tpm(bits)),
    coverage=coverage_from_bits(bits, definition="binary_matrix"),
)
# incluir sia_record em resultado["sia_full"] e manter "sia" compatível.
```

O mesh atual usa `regime="observational"`; para afirmações causais, o patch deve exigir `--tpm-regime interventional` e reprovar/flagar observacional. O `tpm_sha256` deve ser do TPM efetivo (posterior mean), não da matriz de bits; a canonização precisa ser documentada.

---

## 5. Testes T1–T8

Todos os valores esperados vêm da auditoria de 2026-12-23 (seções 3.5, 4, 9.1). **Não foram reexecutados nesta etapa**; a coluna “status” é “não executado”. N=12/N=19 são casos de timeout/erro de orçamento, não φ=0.

| ID | Objetivo | Fixture / entrada | Esperado | Falha se |
|---|---|---|---|---|
| T1 | Zero com cobertura 1,0 e diagnóstico completo | DemoSpins baseline, 5 nós, state `(1,0,1,1,0)`, `IIT_4_0_2026`, TPM interventivo 16 trials/state (seed `20261222`) | `phi=0`, `signed_phi=-0.033067`, `ii=0.191802`, margens C/E `0.018845/0.414114`, `partition_score=0`, `big_phi=1.554217`, 6 distinções/18 relações, `tied=[]`; JSON contém `signed_phi`/`ii` | JSON não trouxer `signed_phi`/`ii`; qualquer valor divergir além da tolerância; `partition_score != 0` |
| T2 | 2023 vs 2026 nos mesmos TPMs | DemoSpins baseline e Kilombo conditioned (controles da auditoria), mesmo TPM/state | 2023 e 2026 coincidem em φₛ/Big Φ/ii nos controles; o zero 2026 vem de `signed_phi<0` (não do cap 2026); 2023 não tem `big_phi` | Divergência não declarada de formalismo; 2023 com `big_phi` não nulo; 2026 com `ii` ausente |
| T3 | XOR determinístico N=3/4/5/6/7 | Anel `sym` (`next_i=x_{i-1} XOR x_{i+1}`), estado `00…0`, ε=0 | `phi=0` e `ii=0` para todos os N (incluindo pares 4/6); Big Φ>0 onde o CES roda; N=7 SIA ~0,94 s, CES não completa | Qualquer N par com `ii>0`; N=3/5/7 com `phi>0`; usar N=7 CES como caso de referência |
| T4 | Ruído/assimetria/primos | N=5 self ≈0,760015; N=7 self ≈0,811189; N=4/6 parity ≈0,608012/0,912019; N=13 self UPPER_BOUND ≈0,431099; noisy_sym N=3/5/7 ε=0,01 ≈0,021695/0,036158/0,050621; N=5 ε=0,20 ≈0,754299; N=5 ε=0,05 ≈0,182629; N=7 ε=0,05 ≈0,255681; `ii=φ` e `cause_state` empatado em noisy_sym; noisy_asym/prime_weights `ii>φ`, φ pequeno, sem tie para δ>0 | φₛ>0 nos casos assimétricos/ruidosos; N=13 roda; N=12 não é referência | Assimetria/ruído não produzir φₛ>0; N=13 não rodar; N=12 usado como referência; `ii=φ` errado em noisy_sym |
| T5 | Dependência de estado | N=5 `sym`, mesmo TPM, estados `00000` e `10000` | `00000=0.754299`, `10000=0` | Estado único no contrato; os dois estados iguais; reprovar registros de estado único |
| T6 | N=10/13/19 e N=12 no orçamento | N=10 self ε=0,1 UPPER_BOUND/SIA; N=13; N=19; N=12 | N=10 φ=0.5913564771744109, ii=1.5200309344504992, margens 2.751060399079259/2.75106039907926, tie `partition`, `partition_score=0.011827129543488218`, ~0,35 s; N=13 φ=0.431099, ~9–10 s; N=19 erro hard 524.288>262.144; N=12 timeout/não viável, não φ=0 | N=12 reportar φ=0; N=19 reportar φ=0 em vez de erro de repertório; N=10/N=13 não completarem no orçamento |
| T7 | Workers | N=10 w1/6/8; N=12 w1/6/8 e EXACT/sym w8 | N=10 φ idêntico; wall ~0,354/0,348/0,348 s (auditoria); N=12 w8 não completa em 590 s, w6 não em 600 s; sem “aceleração mágica” | φ diferente entre workers; N=12 completar por aceleração mágica; wall exato como assertion frágil sem isolamento |
| T8 | Unidade/formalismo/schema | Registros 3.0, 2023, 2026; φ* gaussiano vs φₛ | Rejeitar `big_phi` não nulo em 3.0; rejeitar `phi_star` nats em campo de φₛ ibits; exigir `signed_phi`/`ii` em 2026 ok; exigir `layer/n_features/n_nodes` e `tpm_sha256` | Campo misturado; 3.0 com Big Φ; 2026 sem cap; schema sem denominador de coverage |

Observação sobre T7: tempos absolutos são sensíveis a carga/versão; a auditoria já advertiu que não são benchmarks isolados. Para CI, prefira assertar φ idêntico e ausência de ganho >2×/perda >2× entre w1/w6/w8, não os 0,354/0,348/0,348 exatos. O valor exato deve ser registrado como observação, não como contrato.

### 5.1 Esqueleto pytest (proposta)

```python
# tests/test_dodecatiad_iit_t1_t8.py  (proposta; não aplicado)
import json
import math
import subprocess
import sys
from pathlib import Path

import numpy as np
import pytest

pyphi = pytest.importorskip("pyphi")
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
import iit4_diag as d4  # noqa: E402


def build_ring_tpm(n, mode="sym", eps=0.0, delta=0.0, seed=0):
    rng = np.random.default_rng(seed)
    tpm = np.zeros((2**n, n), dtype=float)
    for s in range(2**n):
        x = np.array([(s >> i) & 1 for i in range(n)], dtype=int)
        if mode == "sym":
            nxt = np.array([x[(i - 1) % n] ^ x[(i + 1) % n] for i in range(n)])
        elif mode == "self":
            nxt = np.array([x[(i - 1) % n] ^ x[(i + 1) % n] ^ x[i] for i in range(n)])
        elif mode == "parity":
            nxt = np.array([1 ^ np.delete(x, i).sum() % 2 for i in range(n)])
        elif mode == "jump":
            nxt = np.array([x[(i - 1) % n] ^ x[(i + 2) % n] for i in range(n)])
        else:
            raise ValueError(mode)
        if eps > 0:
            probs = np.array([v * (1 - eps) + (1 - v) * eps for v in nxt])
            nxt = (rng.random(n) < probs).astype(int)
        tpm[s] = nxt
    return tpm


def analyze_sia(tpm, state, formalism="IIT_4_0_2026", mip_search="EXACT", shortcircuit=True):
    import pyphi
    pyphi.config.progress_bars = False
    sub = pyphi.Substrate(tpm, node_labels=[f"n{i}" for i in range(tpm.shape[1])])
    analysis = pyphi.analyze(sub, tuple(state), formalism=formalism, parallel=False, progress=False)
    sia = getattr(analysis, "sia", None)
    assert sia is not None, "SIA nula; verifique alcançabilidade/reasons"
    return sia


def assert_zero_diagnosis(rec):
    assert rec.status == "ok"
    assert rec.phi == 0.0
    assert rec.signed_phi is not None and rec.signed_phi < 0
    assert rec.ii is not None and rec.ii > 0
    assert rec.partition_score == 0.0
    assert rec.reasons == []
    assert d4.schema_validate(rec) == []


def test_t1_demo_spins_baseline():
    # Requer o gerador exato do probe v2 e o mesmo TPM; ver note de amostragem.
    from snn_iit4_interventional_probe_v2 import build_interventional_tpm
    tpm, _ = build_interventional_tpm("baseline", "DemoSpinsVagusAdapter", 20261222, 16)
    sia = analyze_sia(tpm, (1, 0, 1, 1, 0), "IIT_4_0_2026")
    rec = d4.extract_sia_record(
        sia, run_id="t1", cycle=1, ts=0.0, scale="snn", formalism="IIT_4_0_2026",
        formalism_version=getattr(pyphi, "__version__", "?"), tpm_regime="interventional",
        unit="ibits", layer="nodes", n_features=0, n_nodes=5, state_index=0,
        state=[1, 0, 1, 1, 0], tpm_sha256=d4.tpm_sha256(tpm),
        coverage=d4.Coverage(16, 32, 0, "binary_matrix", "2^5"),
    )
    assert rec.phi == 0.0
    assert abs(rec.signed_phi - (-0.033067)) < 1e-5
    assert abs(rec.ii - 0.191802) < 1e-5
    assert rec.partition_score == 0.0
    assert d4.schema_validate(rec) == []


def test_t2_2023_vs_2026_same_tpm():
    from snn_iit4_interventional_probe_v2 import build_interventional_tpm
    tpm, _ = build_interventional_tpm("baseline", "DemoSpinsVagusAdapter", 20261222, 16)
    r26 = d4.extract_sia_record(
        analyze_sia(tpm, (1, 0, 1, 1, 0), "IIT_4_0_2026"), run_id="t2", cycle=1, ts=0.0,
        scale="snn", formalism="IIT_4_0_2026", formalism_version=getattr(pyphi, "__version__", "?"),
        tpm_regime="interventional", unit="ibits", layer="nodes", n_features=0, n_nodes=5,
        state_index=0, state=[1, 0, 1, 1, 0], tpm_sha256=d4.tpm_sha256(tpm),
    )
    r23 = d4.extract_sia_record(
        analyze_sia(tpm, (1, 0, 1, 1, 0), "IIT_4_0_2023"), run_id="t2", cycle=2, ts=0.0,
        scale="snn", formalism="IIT_4_0_2023", formalism_version=getattr(pyphi, "__version__", "?"),
        tpm_regime="interventional", unit="ibits", layer="nodes", n_features=0, n_nodes=5,
        state_index=0, state=[1, 0, 1, 1, 0], tpm_sha256=d4.tpm_sha256(tpm),
    )
    # O audit afirma coincidência nos controles; o zero 2026 vem de signed_phi<0.
    assert r26.phi == r23.phi
    assert r26.ii == r23.ii
    assert r26.signed_phi == r23.signed_phi


@pytest.mark.parametrize("n", [3, 4, 5, 6, 7])
def test_t3_xor_deterministic_ii_zero(n):
    tpm = build_ring_tpm(n, mode="sym", eps=0.0)
    sia = analyze_sia(tpm, tuple([0] * n), "IIT_4_0_2026")
    rec = d4.extract_sia_record(
        sia, run_id="t3", cycle=n, ts=0.0, scale="xor", formalism="IIT_4_0_2026",
        formalism_version=getattr(pyphi, "__version__", "?"), tpm_regime="interventional",
        unit="ibits", layer="nodes", n_features=0, n_nodes=n, state_index=0,
        state=[0] * n, tpm_sha256=d4.tpm_sha256(tpm),
    )
    assert rec.phi == 0.0
    assert rec.ii == 0.0


@pytest.mark.parametrize("n,mode,expected", [
    (5, "self", 0.760015),
    (7, "self", 0.811189),
    (4, "parity", 0.608012),
    (6, "parity", 0.912019),
])
def test_t4_asymmetric_positive(n, mode, expected):
    tpm = build_ring_tpm(n, mode=mode, eps=0.0)
    sia = analyze_sia(tpm, tuple([0] * n), "IIT_4_0_2026")
    rec = d4.extract_sia_record(
        sia, run_id="t4", cycle=n, ts=0.0, scale="xor", formalism="IIT_4_0_2026",
        formalism_version=getattr(pyphi, "__version__", "?"), tpm_regime="interventional",
        unit="ibits", layer="nodes", n_features=0, n_nodes=n, state_index=0,
        state=[0] * n, tpm_sha256=d4.tpm_sha256(tpm),
    )
    assert rec.phi is not None and rec.phi > 0
    assert abs(rec.phi - expected) < 2e-5


def test_t5_state_dependence_n5_sym():
    tpm = build_ring_tpm(5, mode="sym", eps=0.0)
    r0 = analyze_sia(tpm, (0, 0, 0, 0, 0), "IIT_4_0_2026")
    r1 = analyze_sia(tpm, (1, 0, 0, 0, 0), "IIT_4_0_2026")
    # Os valores da auditoria: 0.754299 vs 0.
    assert abs(r0.phi - 0.754299) < 2e-5
    assert r1.phi == 0.0


def test_t6_n10_n13_n19_status():
    # N=10/13: value; N=19: hard error; N=12: timeout/error, never phi=0.
    tpm10 = build_ring_tpm(10, mode="self", eps=0.1)
    s10 = analyze_sia(tpm10, tuple([0] * 10), "IIT_4_0_2026", mip_search="UPPER_BOUND")
    assert abs(s10.phi - 0.5913564771744109) < 1e-12
    assert abs(s10.intrinsic_information - 1.5200309344504992) < 1e-12

    tpm19 = build_ring_tpm(19, mode="self", eps=0.1)
    with pytest.raises(Exception) as exc:
        analyze_sia(tpm19, tuple([0] * 19), "IIT_4_0_2026")
    assert "524288" in str(exc.value) or "262144" in str(exc.value) or "repert" in str(exc.value).lower()


def test_t8_schema_rejects_unit_mixups():
    base = dict(
        run_id="t8", cycle=1, ts=0.0, scale="d12", formalism="IIT_3_0",
        formalism_version="x", tpm_regime="interventional", unit="bits",
        layer="nodes", n_features=0, n_nodes=4, state_index=0, state=[0, 0, 0, 0],
        mip_search="EXACT", shortcircuit_sia=True, workers=1, budget_s=600.0,
        status="ok", phi=1.5, signed_phi=None, ii=None, big_phi=None,
        big_phi_scope="not_defined_3_0", coverage=d4.Coverage(0, 0, 0, "binary_matrix", "n/a"),
        tpm_sha256="a" * 64,
    )
    rec = d4.Iit4Record(**base)
    assert d4.schema_validate(rec) == []

    bad = d4.Iit4Record(**{**base, "formalism": "IIT_3_0", "big_phi": 1.0})
    assert d4.schema_validate(bad) != []

    bad2 = d4.Iit4Record(**{**base, "formalism": "IIT_4_0_2026", "unit": "nats",
                           "signed_phi": 0.1, "phi": 0.1, "ii": 0.2})
    assert d4.schema_validate(bad2) != []
```

Notas de execução:

- O `Coverage` do T1 usa `binary_matrix` porque o probe v2 mede 16/32 estados *next* amostrados, não o suporte exato do TPM estimado. Se o contrato exigir `tpm_support`, recalcule a cobertura sobre o TPM/analítico e registre a definição; não rotule a contagem empírica de `build_interventional_tpm` como suporte do TPM.
- T1/T2 dependem do gerador exato do probe v2 e do TPM de 16 amostras; o TPM é quantizado em 1/16 e sem CI. Os valores da auditoria podem variar se a semente/ordem de amostragem mudar; fixe `seed` e `trials`.
- T3/T4 usam TPM determinístico/ruído; o N=7 determinístico completa em SIA (~0,94 s) mas o CES completo não. Não rode CES nos testes de φ=0.
- O N=12 não entra no pytest rápido; rode em subprocess com `timeout` e aceite `status in ("timeout","error")`, nunca `ok` com φ=0. O N=19 também deve ser testado como erro de repertório, não como φ=0.
- T7 é um teste de integração lento; se ficar em CI, marque `@pytest.mark.slow` e compare φ, não wall exato.
- T8 deve rodar em CI rápido, validando o DDL/schema e as regras de unidade.

---

## 6. Observado vs inferido vs não verificado

### 6.1 Observado diretamente `[OBS]`

- Conteúdo e linhas dos arquivos listados em 1.1; hashes em 1.3.
- Esquema atual de `iit_cycles` (30 colunas), `service_metrics`, `service_runs`, `service_state`; `dodecatiad_iit_cycles` não existe; contagens 14.447/317.831/7/12; distribuição de `n_vars`/`n_samples`/`method`/`status`; `source=/proc/stat`.
- DDL e amostra de `dodecatiad_snapshots` (218 linhas; `phi=8.878521735832347`).
- `dodecatiad_live.json`: cycle 53075, 83 chaves em `houses`, `phi=8.878521735832349`, `phi_iit_normalized=0.5919014490554899`, ausência de `d12/d13/d15/d27/q19`.
- `metrics.json` do IIT: schema e chaves de `domain` (tabela 3.2); exemplo `phi=0.017035736144760394`, `exact=true`, `brute_force`, `partition_coverage=1.0`; `db_path=/tmp/omnimind/run/iit/state.sqlite`.
- Código: `crossdomain_ingest.rs` L36–131/L464–524/L569–690; `loop_engine.rs` L1366–1380/L1715–1717; `federation.rs` L560–566/L649–652/L866–867/L1155–1170/L1327–1342/L1543; `iit4_mesh_offline_v2.py` L5–6/L314–326/L329–458/L497–518/L521–596; `snn_iit4_interventional_probe_v2.py` L22–100; `omnimind-iit` L54–56/L336–376/L460–525/L579–831/L896–1006; `lib.rs` L4–22.
- PyPhi 2.0: `positive_part=max(0,x)` (`pyphi/utils.py:158–160`); `SystemIrreducibilityAnalysis` fields/properties (`signed_phi`, `partition_score`, `partition_margin`, `runner_up`, `state_margins`, `tied_selections`, `intrinsic_information`, `intrinsic_specification`, `intrinsic_differentiation`, `cause/effect.signed_phi`, `partition.num_connections_cut()`); `_cap_one` em `pyphi/formalism/iit4/__init__.py:1225–1245`; construção do SIA em L1155–1170.
- DDL proposto em SQLite de scratch: 5 válidos, 8 inválidos rejeitados (com o artefato de PK duplicate descrito em 3.6).
- `PRAGMA integrity_check=ok` nos dois SQLite.

### 6.2 Inferência `[INF]`

- Não há acoplamento causal `d*` ↔ 4/6 nós: ausência de chamada/passagem de dados nas cadeias lidas + reuso da chave `phi`. A ausência de uma chamada é forte, mas não uma prova de inexistência em qualquer código não lido (por exemplo, binários, plugins, outros scripts não listados).
- O `phi` do loop é heurística, não IIT: a fórmula L1366–1380 é observada; classificá-la como “proxy de material/escala” é interpretação.
- Os 4/6 são nós pós-exclusão: a código, `RECORTES_META` tem 5/6 candidatos e `len(valid_labels)` pode ser 4; a contagem exata dos runs da auditoria não foi verificada no repo.
- A auditoria atribui o zero da DemoSpins baseline a `signed_phi<0` na partição que isola `n0`; isso é coerente com os valores e com o código do PyPhi, mas a partição foi identificada na auditoria, não recalculada aqui.
- N=12 como penhasco de orçamento, não φ=0: é a leitura da auditoria e dos tempos; a causa (ties/memória/perfil) não foi fechada.

### 6.3 Não verificado `[NVERIF]`

- T1–T8 **não foram reexecutados**. Os valores esperados são da auditoria; a reprodutibilidade exata depende de PyPhi dev, semente, ordenação de amostragem e carga.
- `cargo test -p omnimind-iit` não foi reexecutado nesta etapa (a auditoria registra 21+1+4+2 passed, 0 failed).
- N=12 não foi perfilado (ties/partições/RSS); a hipótese de explosão de ties não é provada.
- N=19 foi verificado como erro de limite pela auditoria (524.288 > 262.144), não reexecutado aqui.
- Não recalculei o posto de `W(19×42)`, os valores singulares, a distância L1 i5/VM nem os argmax/top-3; esses dados são da auditoria 9.1.8.
- Não verifiquei `dodecatiad_four_versions_canonical.md` (a auditoria diz que não existe localmente); a definição canônica de q19/D27 permanece não auditável.
- Não verifiquei a reprodutibilidade byte a byte dos JSONs/evidence; os hashes são do ponto de inspeção e os dados são vivos.
- Não apliquei o DDL proposto ao `data/run/iit/state.sqlite` nem ao `dodecatiad_live.sqlite`; o teste foi em SQLite de scratch. A migração real exigiria backup/`PRAGMA integrity_check` e plano de rollback.
- Não verifiquei se algum binário/plugin/outro script não listado passa `d*` para PyPhi; a busca por `pyphi` em `crates` não encontrou uso, mas a cobertura é limitada aos arquivos lidos/greps.
- Não validei a estabilidade dos nomes de atributos do PyPhi em versões futuras; a introspecção é na versão instalada (`2.0.0rc5.dev74+ga01f8e9e`, release dev).

### 6.4 Riscos

1. **Nome/`phi` ambíguo**: `phi` no loop/dodecatiad é proxy nats; `phi_star` é Φ* gaussiano nats; `varphi_s` é φₛ ibits. Qualquer agregação entre eles é inválida.
2. **TPM observacional no mesh**: não é `do()`; não sustenta afirmação causal de reorganização/plástica.
3. **Quantização 1/16 e sem CI** no probe v2: zero pode ser contagem, não redutibilidade; o schema proposto exige `trials_per_state`/política e cobertura com definição.
4. **N=12/N=19**: timeout/erro de orçamento/repertório não são φ=0; o schema proposto tem `status` e `phi=NULL` para isso.
5. **Empates/capa**: `partition_score` é antes do cap; `phi` é depois; `runner_up` pode ser positivo com `phi=0`. O schema registra os dois e `tied`.
6. **Dados vivos**: `dodecatiad_live.json`/SQLite mudam; congelar cópias e registrar hashes/timestamps para reprodução.
7. **PyPhi dev**: versão `rc5.dev74+ga01f8e9e`; pinar e reexecutar em release estável antes de promessa de estabilidade.

---

## 7. Próximos passos / definition of done

1. Aplicar em branch separado: `iit4.rs` + `lib.rs` export + `SCHEMA_SQL/TABLES` + `store_iit4_cycle`; `scripts/iit4_diag.py`; patches nos dois scripts. Rodar `cargo test -p omnimind-iit` e os testes T1–T8 em branch/CI.
2. Migração de `dodecatiad_iit_cycles`: criar em novo `state.sqlite` (ou migração versionada) com backup, `PRAGMA integrity_check`, população a partir dos registros PyPhi existentes (se houver) e **sem** reinterpretar `dodecatiad_snapshots.phi` como φₛ.
3. Substituir/rotular o `phi` do loop: manter `phi_proxy`/`phi_iit_nats` com nome explícito; nunca escrever `varphi_s` sem PyPhi/estado/TPM.
4. Padronizar TPM: `--tpm-regime interventional` para causalidade; `--mip-search EXACT|UPPER_BOUND`; `--shortcircuit-sia`; `--coverage-definition`; `tpm_sha256` canônico; congelar sementes/trials.
5. Testes: T1/T2/T5/T8 rápidos em CI; T3/T4 em nightly (N≤7); T6/T7 marcados slow/integração, com N=12/19 como status/timeout, não φ=0; N=10/13 com orçamento explícito.
6. Documentação: separar `features` vs `nodes`, 42 features vs 4/6 nós, nats vs ibits, CES completo vs bound, MIP exato vs upper bound; proibir “42-node mesh” e somas entre φₛ/Φ/φ*.

**Critério de aceitação mínimo:** todo registro com `phi=0` tem `signed_phi`/`ii`/`reasons` (ou `null_sia` + reasons); todo registro tem `state`, `coverage` com denominador, `layer`/`n_features`/`n_nodes`, `mip_search`, `shortcircuit_sia`, `tpm_sha256`; N=12/N=19 são `timeout`/`error`, não φ=0; e `phi_star` nunca aparece em campo de φₛ.

---

## Anexo A — Comandos usados na inspeção (resumo)

```bash
# leitura/read-only
sha256sum crates/omnimind-iit/src/service.rs crates/omnimind-iit/src/lib.rs \
  crates/omnimind-integration-loop/src/federation.rs \
  scripts/iit4_mesh_offline_v2.py scripts/snn_iit4_interventional_probe_v2.py \
  data/run/iit/state.sqlite \
  data/run/integration-loop/federation/dodecatiad_live.json

# SQLite read-only + integrity
/content/venvs/pyphi/bin/python - <<'PY'
import sqlite3
for p in ["data/run/iit/state.sqlite",
          "data/run/integration-loop/federation/dodecatiad_live.sqlite"]:
    con = sqlite3.connect(f"file:{p}?mode=ro", uri=True)
    print(p, con.execute("PRAGMA integrity_check").fetchone()[0])
    print(con.execute("SELECT name FROM sqlite_master WHERE type='table'").fetchall())
    con.close()
PY

# PyPhi version / SIA attributes (introspecção)
/content/venvs/pyphi/bin/python - <<'PY'
import pyphi, inspect
print(pyphi.__version__)
print(inspect.signature(pyphi.analyze))
from pyphi.formalism.iit4 import SystemIrreducibilityAnalysis as S
print([a for a in dir(S) if not a.startswith("_")])
PY

# DDL proposto em scratch (não no repositório)
# ver /root/.hermes/cache/scratch/dodecatiad_iit_schema_test3.sqlite
```

## Anexo B — Registro do teste de DDL (resumo)

| Caso | Resultado |
|---|---|
| 2026 ok zero com cap (`phi=0`, `signed=-0.033067`, `ii=0.191802`) | aceito |
| 2026 ok `big_phi_scope='not_computed'`, `big_phi=NULL` | aceito (com PK distinta) |
| 2026 ok `phi=0.2`, `signed=0.5`, `ii=0.2` (cap ii) | aceito |
| 2023 ok `bits`, `big_phi=NULL`, scope `not_defined_3_0` | aceito |
| 2023 ok `signed=-0.033067`, `phi=0`, `ii=NULL` | aceito |
| `timeout` com `phi` não nulo | rejeitado (`status='ok' OR phi IS NULL`) |
| 2026 `phi=0.5`, `signed=-0.1`, `ii=0.2` | rejeitado (fora do cap) |
| 2026 `phi=0.033067`, `signed=-0.033067`, `ii=0.191802` | rejeitado (phi deveria ser 0) |
| `UPPER_BOUND` com `partition_margin=0.1` | rejeitado |
| 3.0 com `big_phi=1.0` | rejeitado |
| `layer='nodes'`, `n_nodes=0` | rejeitado |
| 2026 ok sem `ii` | rejeitado |
| `coverage_visited=33 > total=32` | rejeitado |

---

**Fecho:** a proposta não afirma que o código atual faça IIT 4.0 nem que os 4/6 daemons sejam acoplados a `d*`. Ela descreve o que existe (features/projeção, phi proxy, Φ* gaussiano, φₛ PyPhi parcial), propõe um contrato e um schema que tornam a grandeza auditável, e deixa explícito o que ainda não foi verificado.
