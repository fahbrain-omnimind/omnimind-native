# Auditoria de fórmulas/thresholds da Dodecatíade (d12/d13/d15/d27/q19) — i5 vs VM Rust, agrupamento bio e mapa de derivações a partir de *Claude Conjectures*

Data: 2026-12-21 (UTC). Escrita apenas em staging. Nenhum arquivo em `/content/omnimind-native/`, `<kilombo-archive>/`, `/content/zenodo_p/` ou `/content/research_revisao/` foi editado, criado ou apagado.

---

## 0. Escopo, método e limites

**O que foi lido (somente leitura):**

1. VM Rust (`/content/omnimind-native/`, HEAD `a451a9b0d8d22a4976bfa1339424c3aed52bc317`):
   - `crates/omnimind-kernel-core/src/crossdomain_ingest.rs` (919 linhas; sha256 prefixo `2a6cedc1d8d4f829`)
   - `crates/omnimind-kernel-core/src/bin/omnimind-bio-ingest.rs` (167 linhas; sha256 prefixo `9e073fe6860ae9b3`)
   - `docs/reports_runtime/dodecatiad_formula_crosswalk_i5_vm_20261218.json` (sha256 prefixo `e3594aad6add9089`)
   - binário `target/release/omnimind-bio-ingest` (12 393 008 bytes; sha256 prefixo `2637bb09d05adc22`)
2. i5 (`<kilombo-archive>/`):
   - `runtime_config/d27_prime_reentry_surface_latest.json` (sha256 `0c519632ff3899fb…`)
   - `runtime_config/crossdomain_bio_atlas_cross_latest.json` (sha256 `366382ba70cec9eb…`)
   - `runtime_config/prime_dodecatiad_cross_version_verification_latest.json`
   - `runtime_config/q19_threshold_memory_execution_surface_latest.json`, `q19_local_closure_audit_latest.json`, `bio_d13_d27_backfill_latest.json`
   - `src/consciousness/integration_loop.py` (sha256 `4d2977d2bc6a75f4…`)
   - `src/quantum/ingestion/clic_tfds_adapter.py` (sha256 `912de045d7cbca1c…`)
3. Versões anteriores: `/content/zenodo_p/zenodo_packs/dodecatiad_v3_publication/REVISAO_CONSOLIDADA_v2_20260812.md` (linhas 58, 103, 127, 158); `/content/research_revisao/research/audit_dodecatiade_20261114/pre_restart/dodecatiad_live.json`.
4. `/content/bio_data/` (ENCODE 5,7 GB; Hi-C multispecies 2,6 GB) e `/tmp/omnimind/staging/claude-conjectures/` (270 entradas, schema, `index.jsonl`).

**Limites explícitos (honestidade antes dos resultados):**

- `/tmp/hf_q19` **não existe mais**. O atlas `crossdomain_bio_atlas_cross_latest.json` aponta para `/tmp/hf_q19` com 6 parquets (27 745 pontos / 2 717 séries), mas esse diretório foi removido. O atlas é um artefato registrado, **não reproduzível** a partir do caminho atual.
- `dodecatiad_four_versions_canonical.md` é citado pela revisão v3 como referência canônica, mas **não existe** em `/content` (busca por nome retornou 0). Portanto a definição "canônica" de q19/D27 não é auditável localmente; só se auditam os artefatos que existem.
- Não há dados de MassSpec/Enveda-180, GTEx, RNA-seq de splicing, FLAIR/phASER, nem anotações de transpoza/introns no disco. Conclusões sobre esses domínios são **derivativas**, não medidas.
- O binário Rust foi construído em `target/release` (23:10) e o working tree tem `Cargo.lock` modificado + `runtime_config/` e `docs/OPERATIONAL_FLOW_BENCHMARK.md` não rastreados. Ou seja: o binário pode não corresponder exatamente a `a451a9b`; a comparação de fórmulas abaixo é por **código-fonte**, não por binário.

**Ferramentas de verificação usadas:** leitura direta de código/JSON; cálculo de posto e de distância L1 em Python puro (sem numpy no sandbox); inspeção de Parquet com `/content/venvs/omnimind/bin/python` + pyarrow 23.0.1.

---

## 1. Sumário executivo (números que decidem a auditoria)

1. **A montagem dos vetores é a mesma no i5 e na VM; a projeção q19 não.** `assemble_projection` (Rust, L89-131) e `project_d13/d15/d27` (i5, `clic_tfds_adapter.py` L1690-1708) montam exatamente: `d13 = d12 + [boundary]`, `d15 = d12 + lateral(3)`, `d27 = d12 + phi15(15)`, total 42. O que muda é `W`.
2. **Posto da matriz q19: i5 = 2; VM = 19.** Verificado por eliminação gaussiana: `rank(W_i5)=2`, `rank(W_vm)=19` (19×42). No i5, `W[i,j] = sin(2π(17·i/19 + 19·j/42))` é soma de duas funções separáveis → posto 2. Na VM, `W[i,j] = sin(2π(i+1)(j+1)·17/43)` é bilineal → posto 19.
3. **Consequência quantificada:** com o mesmo par (d15, d27), a distância L1 entre os dois q19 é **0,7576510989169802**; o argmax vai de **10** (i5) para **17** (VM); os top-3 são `{10, 15, 5}` vs `{17, 16, 0}`. Ou seja: nomes/posições de "casa" não são transferíveis.
4. **Thresholds de gate (VM):** `coverage <= 0` → `Neg` ("zero_coverage"); `coverage < 0.85` → `Mu` ("partial_coverage"); senão `Pos`. No caminho bio, `coverage` é sempre 1.0 → **só inválido gera Neg**; Mu é inalcançável na prática.
5. **Thresholds de Mesh464 (VM):** pares q19 → `(q[2k]+q[2k+1])·3.5` (clamp 0-1); `nasio_rev` usa os 3 últimos com fator **2,5**; regulatórios copiam `d15[9..14]` cru. Contrato 368 clínicos (48 + 8×40) + 96 regulatórios (6×16) = 464.
6. **M-Lattice (VM):** `w = 1e-6·activity·1.0`; `t = w·0.25`; `c = tanh(w·1e-12)·1.0`; tudo zero se `signal != Pos`. Constantes: `KAPPA_MOD=1e-6`, `Q_SI=1.0`, `A_TERMO=0.25`, `DELTA_CR_SATURATION=1.0`.
7. **Medição bio já rodada (VM, puro Rust):** 3 arquivos, 500 linhas projetadas, `q19_l1_norm_mean=1.0`, `q19_pairwise_l1_min=2.2128346828520495e-9`, `q19_max_distinct_count=499`, `mesh_freud_mean=0.3888078419823982`, `mesh_dolto_mean=0.31806477249475285`, `mesh_klein_mean=0.11731569956899308`, `mesh_conflict_mean=0.3007849549685005`. **Interpretação honesta:** isso é um teste de forma/determinismo, não uma medida biológica (ver §3.2).
8. **i5 — nomenclatura é o ponto crítico:** `mu` é um **alias de `maat`/`maat_balance`** (`integration_loop.py` L964-965 e L9854), enquanto `Sinthome` no DKMS é o eixo térmico real e, como casa, cai em `malkuth`; no i5 o `sinthome_index` tem fallback para `instant_cohesion`/`thermal_memory` (crosswalk L48-57). No VM, `Mu` é o **trit neutro (0)**, não uma casa. Três "Mu" diferentes.
9. **Versão anterior com divergência documentada:** a revisão v3 (2026-08-12) registra que q19 foi definida como "INRC" em L11567 enquanto o canônico define "19 superfícies temporais"; D27 "Molecular" vs "Solar"; D13 omitida do glossário (L11204); **duas listas de 12 casas** (L11526 vs L12306-12317); D27 com dimensão inconsistente **25D vs 27D** (L11576/11588/12336). Isso explica por que comparar "versões" por nome de casa é perigoso.
10. **Fechamento honesto:** só os Grupos 1-2 (ENCODE ChIP e Hi-C de *E. coli* em texto) fecham com dados locais e puro Rust. Hi-C em HDF5 (human/yeast/C. elegans) exige leitor HDF5 ou bridge; MassSpec/GTEx/splicing **não fecham** sem download; as 4 conjecturas com `validation[]` (31, 33, 34, 32) já são *findings* experimentais publicados e **não** são reproduzíveis por esses dados.

---

## 2. Tabela comparativa de fórmulas e thresholds

### 2.1 VM Rust — fonte primária (`crossdomain_ingest.rs`, HEAD a451a9b)

**Q19 — `project_q19` (L62-87):**

```
concat[0..15]  = d15
concat[15..42] = d27
W[i,j] = sin( 2π · (i+1) · (j+1) · 17/43 )      i=0..18, j=0..41
raw[i] = | Σ_j W[i,j] · concat[j] |
se l1 > 1e-12:  raw[i] /= l1
```

- Matriz 19×42, **posto 19** (verificado). O comentário do código diz explicitamente: "Product-frequency sine kernel over prime 43: full rank (19) instead of rank-2 additive phase."
- Normalização: divisão por `l1` se `l1 > 1e-12`; senão vetor zero. **Não** há epsilon adicionado ao denominador (diferença de 2 ordens de grandeza em relação ao i5, que usa `sum + 1e-10`).
- `activity = max(q19)` (L110).

**Montagem — `assemble_projection` (L89-131):**

```
d13[0..12] = d12 ;  d13[12] = boundary
d15[0..12] = d12 ;  d15[12..15] = lateral
d27[0..12] = d12 ;  d27[12..27] = phi15
```

Consequência aritmética verificada por teste (`d13_boundary_at_index12_is_inert_downstream`, L756): `d13[12]` **não alimenta** q19, porque q19 usa `d15` e `d27`, e nenhum dos dois contém `boundary` em índice 12. Já `d15[12..15] = (nov, coh, con)` **alimenta** q19. Isso é uma assimetria real: o "boundary" do D13 é ortogonal à projeção; a tríade epistêmica do D15 não é.

**Gate trino (L111-117):**

```
coverage <= 0.0        -> Neg, mu_reason="zero_coverage"
coverage <  0.85       -> Mu,  mu_reason="partial_coverage"
senão                  -> Pos, mu_reason=None
```

**Mesh464 — `project_to_mesh_464` (L531-553):**

```
freud      = (q[0]+q[1]) * 3.5   clamp[0,1]
ferenczi   = (q[2]+q[3]) * 3.5
klein      = (q[4]+q[5]) * 3.5
winnicott  = (q[6]+q[7]) * 3.5
dolto      = (q[8]+q[9]) * 3.5
lacan      = (q[10]+q[11]) * 3.5
groddeck   = (q[12]+q[13]) * 3.5
nasio_pain = (q[14]+q[15]) * 3.5
nasio_rev  = (q[16]+q[17]+q[18]) * 2.5
reg_uncertainty = d15[9];  reg_conflict = d15[10];  reg_fatigue = d15[11]
reg_relief      = d15[12]; reg_confab_alarm = d15[13]; reg_social_val = d15[14]
```

Contratual: `MESH_CLINICAL_DIM=368` (Freud 48 + 8 blocos × 40), `MESH_REGULATORY_DIM=96` (6 × 16), total **464** (`MESH_464_TOTAL_DIM`). `to_464d_vector` preenche cada bloco com escalar constante (não distribui por dimensão interna).

**Adaptador aberto — `ingest_knowledge_domain` (L599-661):**

```
max_abs = max_i |obs_i| , mínimo 1e-12
d12[i]  = clamp( 0.50*|obs[i%n]|/max_abs + 0.30*coh + 0.20*nov , 0, 1 )
phi15[i]= clamp( 0.40*|obs[i%n]|/max_abs + 0.35*nov + 0.25*con , 0, 1 )
scale: BiologicalCellular -> HomeostasisD12_08 ; NeuroConnectome -> Relational ; outro -> Symbolic
assemble(d12, boundary=coh, lateral=(nov,coh,con), phi15, coverage=1.0)
epistemic_reward = clamp( 0.45*nov + 0.35*coh + 0.20*(1 - 0.5*con), 0, 1 )
net_symbolic_drive = clamp( epistemic_reward - 0.5*processing_cost, -1, 1 )
```

Caminho inválido (observáveis vazios/não finitos ou escalar não finito): tudo zero, `Neg`, `coverage=0`, `reward=0`, `cost=1.0`, `net=-0.5`.

**M-Lattice — `build_m_lattice_modulation` (L300-324):**

```
se Pos:  w = 1e-6 * activity * 1.0
         t = w * 0.25
         c = tanh(w * 1e-12) * 1.0
senão:   w=t=c=0
```

**Extractores (resumo dos thresholds que aparecem no código):**

- `extract_gw_strain`: exige `len(samples) >= 32`, `sample_rate_hz > 60`, todos finitos; senão projeção zeros. Usa `goertzel_power` (L134-150) e normaliza por pico; `boundary = (1 - rms/peak)` clampado; `lateral[2] = |e_left - e_right|/(e_left+e_right)`; `lateral[1] = (kurt/(kurt+3))`; `lateral[0] = (rms/0.5)`; `phi15[i] = (sub_rms/rms).clamp(0,3)/3`.
- `extract_qml_latent`: `eta = 3*mean` clampado em `[-3.9, 3.9]`; termos `(a0/(a0+1))` e `|eta0-eta1|/7.8`; `theta = π·v0[i].clamp(-1,1)`.
- `extract_neuro_brain_rsn`: exige >= 7 sinais; normaliza por `max_abs` antes de variância (evita overflow com 1e200); `boundary = std/max_abs`; `phi15[i] = 0.5 + 0.5*tanh((a-b)/max_abs)`.
- `extract_cellular_spatial`: densidades >= 0 e finitas; `mean_d` calculado após dividir por `max_d`; `phi15 = 0.5*d + 0.3*boundary + 0.2*metabolic`.
- `extract_morphological_dendritic`: `twonn_norm = (twonn_dim/16).clamp(0,1)`; `phi15 = 0.4*b + 0.4*boundary + 0.2*twonn_norm`.

### 2.2 i5 — `integration_loop.py` + `clic_tfds_adapter.py`

**Mapa D15 → houses (`_POTENCY_BOOT_D15_MAP`, L496-512):**

| sector | house key | sector | house key |
|---|---|---|---|
| 1 | `phi` | 9 | `omega` |
| 2 | `psi` | 10 | `gamma` |
| 3 | `sigma` | 11 | `zeta` |
| 4 | `epsilon` | 12 | `plit_contradiction` |
| 5 | `lambda` | 13 | `isfet` |
| 6 | `axe` | 14 | `rekh` |
| 7 | `aleph` | 15 | `seshet` |
| 8 | `maat` | | |

É um mapa **de rótulos**, não de fórmula: 12 casas canônicas + 3 overlays. O módulo `PotencyBoot` é **opcional e desligado por padrão** (`OMNIMIND_POTENCY_BOOT_ENABLED=0`), com `alpha=0.15`, `SHADOW=1` por padrão, log-space por padrão; `SHADOW` tem precedência sobre `APPLY`. Portanto, no estado default, esse mapa **não altera** o vetor D15 — ele só pesa um A/B opcional.

**Nomenclatura (L964-965 e L9854):**

```
"mu"   <-> ("mu", "maat", "maat_balance")
"maat" <-> ("maat", "mu", "maat_balance")
houses_metadata["mu"] = float(maat_balance)
```

Ou seja: no i5, `mu` **é** `maat_balance` (Omni-verdade/Ma'at), e não o eixo DKMS `Mu` (loadavg[1]·1000). O crosswalk registra essa homonímia como armadilha (L22-27, L42-57).

**Derivados D13 (L9857-9880):**

```
axiom  = clip(blit_axe / 100.0, 0.0, 1.0)
kether = clip( 0.55*clip(phi_operational_support,0,1)
             + 0.45*clip(sigma,0,15)/15.0, 0.0, 1.0 )
```

**Clamps:** por casa, `np.clip(..., 0, 1)`; o dicionário `houses` do snapshot tem **103 chaves**, incluindo aliases (`lambda_vibration`, `axe_vitality_100`, `aleph_resonance`, `maat_balance`, `omega_teleology`, `gamma_flow`, `zeta_void`, `plitogenic_contradiction`, `isfet`, `rekh`, `seshet`) e derivados (`phi_iit_*`, `epsilon_*`, `qbf_*`, `aer_*`, `rizo_*`, `inrc_field`, `cn_regime`). Isso é um risco de colisão de índice: o mesmo sinalizador aparece com nomes diferentes, e qualquer código que induza um vetor por "chave ordenada" herda duplicatas.

**Sinthome / Malkuth:** o crosswalk (L48-57) descreve a cascata `houses['sinthome']` → `sinthome_data.measurement.measured_tensor_value` → fallback `instant_cohesion` ou `thermal_memory`, e alerta que o fallback torna o Sinthome **parcialmente redundante** com a coesão que alimenta o Omega. No snapshot antigo, `malkuth = 0,40618669525915596` é **independente** de `mu = 0,791525989464791` — ou seja, quando há medição própria, não é alias; quando não há, cai no fallback.

**Q19 no i5 (`clic_tfds_adapter.py` L1714-1747):**

```
W[i,j] = sin( 2π · (17·i/19 + 19·j/42) )     i=0..18, j=0..41
q19 = |W · [d15; d27]| ;  q19 /= (sum(q19) + 1e-10)
```

Posto **2** (verificado). `project_d12/d13/d15/d27` (L1685-1708) montam os mesmos blocos do Rust: `d13 = d12 + [max(0,boundary)]`, `d15 = d12 + lateral`, `d27 = d12 + phi15`.

**Observação de versionamento:** `crossdomain_bio_atlas_cross_latest.json` carrega `projection_matrix.kind="rust"`, `rank=19`, e uma nota explícita: "Duas matrizes 19×42 homônimas coexistem sob o nome 'q19': 'rust' (posto 19, em crates/omnimind-kernel-core) e 'python_i5' (posto 2, no i5). Escolha explícita e versionada." Isso é a única peça de documentação que trata a escolha como deliberada — e é coerente com o código.

**D27 / prime reentry (`d27_prime_reentry_surface_latest.json`):**

- Posições abertas: **4** (q13, q17, q19, q23).
- Melhor primeira posição: q13 → `malkuth` (score 0,510975, estável em 4 leituras).
- Melhor posição de restrição: q19 → `epsilon` (0,608205; cross_reader 0,6736; kernel_runtime 1,0), seguido de `axiom` (0,437027) e `malkuth` (0,381375).
- q17 e q23 → `epsilon`; Bergson: q13 `habit_material_continuation`, q17 `duree_open_photosphere`, q19 `memory_contraction_core`, q23 `virtual_reserve_future_band`.
- Fronteira explícita: `candidate_ranking_not_closed_assignment=true`, `do_not_use_as_final_ground_truth=true`.

**Verificação aritmética de versões (`prime_dodecatiad_cross_version_verification_latest.json`):**

```
resíduos D15 acessíveis para p > 5:  [1, 2, 4, 7, 8, 11, 13, 14]
casas D12 acessíveis para p > 3:     [1, 5, 7, 11]
padrões twin-prime em D15 permitidos: 2->4, 11->13, 14->1 (ambos os resíduos primos-acessíveis)
```

Isso é uma regra aritmética de posições, não uma fórmula de valores: vale para qualquer versão que herde a numeração por primos.

### 2.3 Versões anteriores (d12/d13/d15)

**`/content/zenodo_p/zenodo_packs/dodecatiad_v3_publication/REVISAO_CONSOLIDADA_v2_20260812.md`:**

- L58/L103/L127: divergências com o canônico — **q19** (L11567 define "INRC"; canônico define "19 superfícies temporais"), **D27 Molecular** atribuída ao canônico (L12274; canônico diz D27 Solar), **D13 omitida** do glossário (L11204), **duas listas de 12 casas** (L11526 vs L12306-12317), **D27 25D vs 27D** (L11576/11588/12336).
- L103: ~40 erros aritméticos/factuais e corrupções heredadas (`reg\times` 51×, `\*\*` 279 linhas, `X*{` 30×), além de divergência de métricas (CCA/Procrustes 0,8432 vs 0,90-0,91 sem distinção declarada).
- L158: ação pendente "Reconciliar divergências com o canônico (q19, D27 Molecular, D13, lista 12 casas, d27 25D vs 27D)".
- O documento **não** contém a matriz 19×42 nem a normalização L1; contém nomes de casa, dimensões e divergências.

**`/content/research_revisao/research/audit_dodecatiade_20261114/pre_restart/dodecatiad_live.json`** (snapshot i5, 2026-11-15):

- `houses` com 103 chaves; valores canônicos: `phi=0,2924735559209188`, `psi=0,9990067292769897`, `sigma=0,6742631345097266`, `epsilon=0,7491214551159592`, `lambda=0,5`, `axe=100,0`, `aleph=0,5`, `maat=maat_balance=0,791525989464791`, `omega=0,85`, `gamma=1,0`, `zeta=1,0`, `plit_contradiction=0,1`; overlays `isfet=0,3273647701001152`, `rekh=0,6745893640943006`, `seshet=0,8028252138424352`; extras `mu=0,791525989464791`, `axiom=1,0`, `kether=0,3958483416981174`, `malkuth=0,40618669525915596`.
- `rizo_capacity.dimensions`: D12 (H12, G0,420666, V0,56654), D13 (H13, G0,102251), D15 (H15, G0,127485), D27 (H7, S12, G0,156113, V0,988092), **Q19 (H19, G0,5, S19, V0,0, L_sep0,25, C_eff135,375, N_eff135,375)**.
  - Leitura: Q19 com `V=0,0` nesse snapshot é vetor degenerado/proxy, não uma projeção rank-19; `D27` com H=7/S=12 indica colapso de resolução. Isso é o oposto do que a VM mede (posto 19, valores não nulos) — mais um motivo para não misturar superfícies.

**O que existe e o que não existe nessas versões:**

- Existe: rótulos de casas, aliases, mapa D15→houses (i5), regras aritméticas por primos, snapshots com valores, relatórios de divergência.
- Não existe: `W` 19×42, normalização L1, contrato 464D, gate trino de cobertura, M-Lattice com `KAPPA_MOD`/`A_TERMO` — nada disso está nos artefatos anteriores auditados.

### 2.4 O que é comparável e o que não é

| Aspecto | Comparável? | Por quê / como usar |
|---|---|---|
| Estrutura de blocos D12/D13/D27 (12+3, 12+15) | **Sim** | Montagem idêntica nos dois corpos (`assemble_projection` vs `project_d15/d27`). |
| Ordem dos 42 inputs para q19 | **Sim, por convenção** | D15 (15) seguido de D27 (27) nos dois. Mas a correspondência semântica de cada índice não é documentada no Rust. |
| Matriz q19 / posto / normalização | **Não** | Posto 2 vs 19; epsilon 1e-10 vs 1e-12; kernels diferentes (soma separável vs produto-frequência). |
| Nomes de casas (`phi`, `maat`, `malkuth`…) | **Parcialmente** | Nomes existem no i5; o vetor da VM é **sem nomes** (apenas posições). Nomes da VM aparecem só na Mesh464 (Freud, Klein, Nasio…). |
| `mu` | **Não** | i5: alias de `maat_balance`. DKMS: loadavg. VM: trit 0. Três grandezas. |
| `Sinthome` | **Não** | i5: 13º eixo DKMS (témprica) + `sinthome_index` com fallback; VM: `malkuth` casa ativa usada em `macro_stark` e `systemic_stupidity`. |
| D15 = 12 casas + 3 overlays | **Não diretamente** | i5: overlays = `isfet`/`rekh`/`seshet`, e `plit_contradiction` é a casa 12. VM: d15[12..15] = `(nov, coh, con)`. Mesmo comprimento, conteúdo semântico diferente. |
| Gate trino | **Não** | Só a VM tem gate de cobertura (0,0 / 0,85). O i5 tem sinthome/cn_status, não esse gate. |
| Mesh464 464D | **Não** | Exclusivo da VM (i5 tem dicionário de casas e `rizo_capacity`, não 464D). |
| Regra aritmética por primos (D12/D15) | **Sim** | `prime_dodecatiad_cross_version_verification_latest.json` é independente de corpo e pode ser aplicada a ambos. |

Regra de ouro (do crosswalk, L94-98): comparar **regimes**, não transferir valores; não comparar `omega` de DKMS (uptime) com `omega` canônico (teleológico); não usar `sinthome_index` do i5 como se fosse `malkuth` ativo da VM.

---

## 3. Agrupamento dos experimentos/dados pendentes na VM para fechamento honesto

### 3.1 Inventário real dos dados

**`/content/bio_data/encode-chip-seq-vetorizado/` (5,7 GB)**

- `stage1_fixed_bins/stage1_chr*.npz`: **23** cromossomos (inclui chrM, chrY, chrX).
- `stage2_peaks/stage2_peaks.tsv` (44,7 MB): colunas `chrom, start, end, width, track, peak_value, z_score`; primeira linha `chr1 4492000 4494000 2000 ENCSR349EHZ_ENCFF051QFU 42.77 6.83`.
- `stage2_peaks/stage2_embeddings.npz` (9,1 MB) e `stage2_manifest.json`.
- Parquet (3 arquivos, inspecionados com pyarrow 23.0.1):
  - `stage1_fixed_bins_summary.parquet`: **66 linhas**; cols `chrom, key, len(int64), dim, mean, std, nonzero_frac`.
  - `stage2_embeddings.parquet`: **499 402 linhas**; cols `d0..d8` (float32, 9 dimensões).
  - `stage2_peaks.parquet`: **499 402 linhas**; cols `chrom, start, end, width, track, peak_value, z_score`.
- Sumarizadores: `dodecatiad_encode_v4_summary.json` (2026-09-06) com `surfaces_canonical_V`/`surfaces_real_V` para D12/D13/D15/D27/Q19/Freud10D/INRC (H, G, S, C_eff, N_eff), `n_total_canonical_V ≈ 1137,02`, `n_total_real_V ≈ 1163,83`, `G_freud10d_measured = 0,313016`, `V_freud10d_real = 0,706965`, `V_inrc_real = 0,133276`.

**`/content/bio_data/omnimind-hic-multispecies/` (2,6 GB)**

- `ecoli/`: 6 matrizes texto 10 kb (`GSM8885042..8885047`, condições 24H/96H e dois estrains cWX2200/cWX2979), 1,3 MB no total.
- `human/GSE318239_GM12878_Direct_CAD-C_S_M_merged_igdiag1.mcool` (GM12878, uma única célula).
- `yeast/`: 2 `.cool.gz` (S288c, DSB chr3 rDNA, normal `q20` e `parasplit`).
- `celegans/`: 2 `.cool.gz` (GSM5982750, GSM5982739).
- `.cache/huggingface` presente (downloads anteriores).

**Ausências relevantes:** `/tmp/hf_q19` (6 parquets HNSCC do atlas) não existe; não há Enveda-180/MassSpecGym, GTEx, RNA-seq de splicing, nem anotações de transpoza/introns.

### 3.2 O que `omnimind-bio-ingest.rs` faz — e o que não faz

Código (167 linhas): lê Parquet via `arrow`/`parquet`, para cada linha coleta **todas** as colunas numéricas não nulas (`Float64/Float32/Int64/Int32`), aplica `abs()`, e monta `KnowledgeDomainSignal { domain: BiologicalCellular, observables, novelty: 0.5, coherence: 0.5, contradiction_density: 0.5, processing_cost: 0.1 }`. Depois chama `ingest_knowledge_domain` e reporta L1, mínimo pareado, contagem de chaves distintas (arredondada `max*1e9`) e médias de Freud/Dolto/Klein/conflict.

Consequências, verificadas no código:

1. **Sem semântica de domínio:** `start`, `end`, `width` de peaks entram como observables junto com `peak_value`/`z_score`. O pipeline mede forma, não biologia.
2. **Epistêmico constante:** com `nov=coh=con=0,5` e `cost=0,1`, `epistemic_reward = 0,55` e `net_symbolic_drive = 0,50` para **todas** as linhas. A dimensão de recompensa não discrimina nada.
3. **Gate sempre Pos:** `coverage=1.0` em todo caminho válido; `Mu` exigiria cobertura entre 0 e 0,85, o que não ocorre.
4. **Determinismo, não validação:** os números do JSON (`q19_l1_norm_mean=1.0`, `499` chaves distintas entre 500 linhas, mínimo pareado `2,21e-9`) demonstram que a projeção não colapsa e é estável; não demonstram correlação com nenhum fenômeno biológico.
5. **M-Lattice:** com `Pos`, `w = 1e-6·activity`; valores da ordem de 1e-7 a 1e-6 — não é uma medida de desgaste biológico, é uma projeção contratual.

**Reprodução:** `/content/omnimind-native/target/release/omnimind-bio-ingest /content/bio_data/encode-chip-seq-vetorizado/parquet 500` (saída JSON no stdout; o artefato atual está em `/tmp/omnimind/staging/rust_bio_ingest_encode_20261221.json`). Para inspeção de Parquet sem compilar: `/content/venvs/omnimind/bin/python` + pyarrow.

### 3.3 Grupos de estudo e critério de fechamento

**Grupo 1 — ENCODE ChIP-seq (dados locais; puro Rust viável).**
Objeto: 23 cromossomos, 499 402 peaks/embeddings, 66 linhas de resumo por bin fixo.
Testes possíveis:
- T1.1 Distribuição por `track` de `peak_value`/`z_score` (quantis, cauda, frequência de z>4, z>5).
- T1.2 PCA/UMAP dos embeddings `d0..d8` por cromossomo e por track; variância explicada por PC1-PC3.
- T1.3 Consistência parquet vs TSV vs npz (mesmas contagens, mesmos intervals; divergência = bug de pipeline).
- T1.4 `project_q19`/Mesh464 sobre as 500 linhas (já medido) + reexecução determinística.
Critério de fechamento: (a) contagens 499 402 = 499 402 e 66 = 66 nos três formatos; (b) reexecução do binário reproduz o JSON com diferença 0 (ou < 1e-12); (c) posto 19 e L1 = 1; (d) mínimo pareado e chaves distintas reportados. **Não** conta como fechamento biológico.

**Grupo 2 — Hi-C de *E. coli* em texto (dados locais; puro Rust viável).**
Objeto: 6 matrizes 10 kb (2 estrains × 2 tempos × 2 réplicas).
Testes possíveis:
- T2.1 Simetria `|M - Mᵀ|` máximo e contagem de assimetrias.
- T2.2 Viés de linha/coluna (somas por linha), normalização por visibilidade.
- T2.3 Primeiro vetor próprio da matriz normalizada (proxy de compartimento) e razão de valores singulares; entropia de Shannon das distribuições de linha; entropia de permutação.
- T2.4 Concordância entre réplicas do mesmo condição (correlação de Spearman/PC1).
Critério: thresholds **definidos a priori** (ex.: assimetria máxima tolerada, variância explicada do PC1, correlação entre réplicas) e registrados no mesmo JSON da execução. Sem anotação de GC/compartimento, o PC1 é **proxy**, não chamada biológica.

**Grupo 3 — Hi-C em HDF5 (humano GM12878, yeast ×2, C. elegans ×2).**
Dados presentes (2,6 GB), mas `.mcool`/`.cool` são HDF5. O binário atual só lê Parquet. Portanto: **bloqueado para puro Rust** até (a) adicionar leitor HDF5/cool em Rust (`hdf5`/`cool` via FFI) ou (b) aceitar bridge Python `cooler`. Honestamente: classificar como "fechável apenas com dependência extra", não como "fechado".
Testes: matrizes de contato por resolução, bias, PC1, métricas de loop/compartimento — as mesmas do Grupo 2, por resolução.

**Grupo 4 — MassSpec / Enveda-180 / MassSpecGym.**
Não há dados. Só é derivável como **pipeline**: (i) binarização de m/z, (ii) PCA/CCA entre espectros e abundância, (iii) projeção `ingest_knowledge_domain` com `observables` = features, (iv) q19 rank 19. Sem dados e sem ground truth, o resultado é **exploratório**, não confirmatório. Se o operador baixar, o critério de fechamento é reprodutibilidade e estabilidade de componentes (bootstrap), não "validação da conjectura".

**Grupo 5 — GTEx / splicing / frameshift (281, 25).**
Não há dados (nem GTEx, nem RNA-seq, nem anotações de splicing). A derivação existe (GENCODE/Ensembl + contadores de junção + FLAIR/phASER), mas o input está ausente. **Bloqueado por dados**, não por método.

**Grupo 6 — Validação experimental das 4 *findings* (31, 33, 34, 32).**
Já são `finding` com `validation[]` citando experimentos (classe cell-free, cleavages, mutações de sítio ativo). Nossos dados **não** as reproduzem: são ensaios de nuclease/inteinas/substrato. Qualquer "teste em Rust" seria só uma recapitulação teórica, não validação.

**Item pendente de governança (não é estudo):** `bio_d13_d27_backfill_latest.json` mostra 3 coleções PPI (19 488 + 2 031 + 8 799) com `updated=0` e `skipped=total` — o backfill é no-op, não fonte de fechamento. E as 4 posições abertas do D27 são *ranking*, não atribuição (`candidate_ranking_not_closed_assignment=true`).

### 3.4 Ordem recomendada (sem wet-lab)

1. Rodar Grupo 1 (T1.1-T1.4) e congelar JSON com hashes dos 3 parquet + contagens.
2. Rodar Grupo 2 (T2.1-T2.4) nas 6 matrizes text, com thresholds pré-registrados.
3. Somente então decidir Grupo 3: adicionar leitor HDF5 em Rust ou aceitar bridge explícito.
4. Grupo 4/5: registrar como "bloqueado por ausência de dados" com o pipeline derivado; não executar com dados sintéticos e chamar de resultado.
5. Grupo 6: não tentar; citar a publicação original.

**Definição de "fechado" para esta auditoria:** um estudo fecha quando (a) o input existe e está versionado (hash), (b) o cálculo é reprodutível (mesma saída), (c) os thresholds estavam declarados antes, e (d) a conclusão é do tipo "medida/ausência", não "validação de tese". Anything else is "exploratório".

---

## 4. Mapa de derivações a partir de *Claude Conjectures*

### 4.1 Esquema real (verificado no schema e nos dados)

`schema/conjecture.schema.json` exige, para **toda** entrada: `id, title, short_title, teaser, status, being_tested, catalog, chapter, position, topics, related, source, significance, summary, main_figure, outcome, evidence, validation, follow_ups, data_sources, references, acknowledgments, disclosure`.

- `evidence[]`: itens `$defs/section` com `label` (`^E[1-9][0-9]*$`), `source_id`, `claim`, `text`, `figures[]`, `limitations?` e `protocol` **obrigatório** com `data[]` (`{name, source}` onde `source` é label `D1..` ou null), `inputs`, `method`, `outputs`, `test`, `controls`, `replicates`.
- `validation[]`: mesma forma, `label` `^V[1-9][0-9]*$`, para experimentos de laboratório.
- `data_sources[]`: `{label: D1.., name, description?, accessions: [{label, url, note?}], table?}`.
- `follow_ups`: `Q1..`; `references[]`; `related[]` IDs.

Contagens medidas nos 270 registros: **270/270** com `evidence>0`, **270/270** com `data_sources>0`, **270/270** com `follow_ups>0`; **apenas 4/270** com `validation>0`: **31, 33, 34 e 32** — todos `status="finding"` e todos com `V1` descrevendo experimentos (classe cell-free, corte de DNA, mutações de sítio ativo). Os 266 restantes são `conjecture` **sem validação**, apenas `data_sources` (SRA/ENA/GenBank/Pfam/GTEx/GNOMAD/etc.).

Consequência metodológica: um teste in silico em Rust **não promove** uma conjectura a `finding`. No máximo gera um `E` novo (evidência analítica) se seguir os campos de `protocol`; e só seria `V` se reproduzisse/validasse um resultado experimental. Recomputar a análise de um `D` existente é replicação, não validação independente.

### 4.2 Domínios e contagens (confiáveis: escopo do catálogo `genome-gazing`)

- Mobile DNA / elementos móveis: **150** entradas (domínio dominante).
- Hi-C / cromatina 3D: **31**.
- Espectrometria de massa / "Massa" (broad): **30** (16 explícitas).
- Splicing/amplo: **121**; trans-splicing: **39**.
- Informação/entropia: **7**.
- GTEx: **2** entradas (IDs **25** e **281**).
- GENCODE: **8** (144, 304, 26, 112, 220, 273, 281, 290).
- ENCODE: **0**; teoria de números: **0**; FLAIR/phASER: **0**.
- IDs próximos usados abaixo: **150** (Group I intron-like splicing via retrotransposons), **281** (sarcalumenin frameshift), **25** (LINC03112 peptide), **321** (telomerase em elementos móveis), **164** (excisão em copépodes), **50** (transposição somática em pepinos-do-mar), **297** (trans-splicing entre cromossomos em aranhas), **39** (DNA swarms em Mucorales), **31/33/34/32** (findings).

### 4.3 Derivações concretas em Rust contra os nossos datasets

Legenda de status: **A** = testável agora com dados locais; **B** = testável se o operador fornecer input anotado; **C** = bloqueado por dados ausentes; **D** = requer wet-lab/publicação experimental.

| ID / domínio | Tese em uma linha | O que nossos dados podem observar | Primitiva Rust | Métrica / threshold proposto | Status |
|---|---|---|---|---|---|
| **150** mobile DNA — Group I intron-like splica em RNAs de fungos/protistas e espalha por retrotransposons | Ribeirão de autocatalise e retrotransposição em RNA | Nada direto: ENCODE é ChIP-seq (sem anotação de introns/ribozimas); Hi-C não tem esses organismos | `ingest_knowledge_domain` (BiologicalCellular) + `project_q19` só se houver intervalos anotados; sem anotação, **não há entrada** | Sem dados: nenhum threshold é definível. Com anotação: enriquecimento de peaks em janelas das máscaras, teste binomial, fold-change e bootstrap | **B/C** |
| **31** Hi-C — 31 entradas de organização 3D | Estrutura 3D afeta função/replicação | Matrizes de contato de E. coli (6), GM12878 (1), yeast (2), C. elegans (2); sem anotação de domínios | T2.1-T2.4 (simetria, viés, PC1, entropia, réplica) | Assimetria máxima; variância do PC1; correlação de réplicas; entropia normalizada. Thresholds **a priori** | **A** (E. coli) / **C** (HDF5 sem leitor) |
| **30** MassSpec — 30 entradas (16 explícitas) | Tradução/ códons não canônicos e proteomas | Nenhum dado de espectrometria no disco | Pipeline derivado: binarização m/z → features → `ingest_knowledge_domain` → q19 | Sem dados: indefinível. Com dados: estabilidade de componentes (bootstrap), CCA | **C** (exploratório se baixado) |
| **281** splicing/GTEx — frameshift no *SRL* (sarcalumenin) | Frameshift comum encurtar a forma longa | Sem RNA-seq/GTEx/anotação de splicing; ENCODE é ChIP | Só pipeline: anotação GENCODE + contadores de junção; sem entrada, nada | Sem dados: indefinível | **C** |
| **25** GTEx — LINC03112 codifica peptídeo conservado | uORF/peptídeo conservado | Sem RNA-seq/ribossoma/GBrain | Pipeline: alinhamento + abdupção; sem entrada | Sem dados | **C** |
| **321** mobile DNA — telomerases em elementos móveis | Transferência/de novo telômeros | Sem genomas/metagenomas locais | Pipeline: alinhamento de domínios PF12009/PF00078/PF11917; sem entrada | Sem dados | **C** |
| **164** mobile DNA — excisão em copépodes | Eliminação programada de DNA | Sem genomas de copépodes/plankton | Pipeline: long reads + anotação; sem entrada | Sem dados | **C** |
| **50** mobile DNA — transposição somática em pepinos-do-mar (finding/`tested=True`) | Receptores somáticos por transposição | Sem genoma/reads desse organismo | Pipeline: longo/short reads + anotação; sem entrada | Sem dados | **C** |
| **297** splicing — trans-splicing entre cromossomos (aranha/acrídio) | Exons de cromossomos diferentes no mesmo mRNA | Sem RNA-seq/espécie | Pipeline: junções trans-chromossômicas; sem entrada | Sem dados | **C** |
| **39** mobile DNA — DNA swarms em Mucorales (+ Hi-C libraries) | Genoma fragmentado em ectocromossomos | Sem dados desse grupo; Hi-C local é de outras espécies | Pipeline: montagem + anotação de ectocromossomos; sem entrada | Sem dados | **C** |
| **31/33/34/32** findings experimentais | Nucleases/inteinas/Ebg | Nenhum ensaio correspondente | Nenhuma primitiva aplicável | — | **D** (citar publicação) |

**Derivação que realmente fecha (Grupo 2, Hi-C):** a partir de `GSM8885044…matrix.txt.gz` (texto, 10 kb), em Rust puro: ler matriz, verificar simetria, normalizar por visibilidade, calcular SVD, obter PC1, entropia de Shannon/permutação e correlação entre réplicas. Isso testa a **classe** de tese "organização 3D está presente e é reproduzível" — não uma conjectura específica das 31. Para sustentar multicruzamento, seria necessário casar cada uma das 31 com uma assinatura mensurável; sem o catálogo de assinaturas por entrada, o resultado é "classe confirmada, itens não atribuídos".

**Derivação que não fecha:** MassSpec (30) e splicing/GTEx (281/25) não têm dados; qualquer número produzido com dados sintéticos seria fabricação de resultado, não derivação.

### 4.4 Como registrar o resultado do teste no esquema (template)

Se o operador rodar um teste e quiser registrá-lo, o item deve seguir o schema. Esqueleto mínimo (valores fictícios apenas para ilustrar os campos obrigatórios):

```json
{
  "label": "E1",
  "source_id": "rust-hic-ecoli-t2",
  "claim": "A matriz de contato E. coli é simétrica e o PC1 explica X% da variância",
  "text": "Método: ... Inputs: GSM8885044... Outputs: ... Test: ... Controls: ... Replicates: 6 matrizes / 2 condições",
  "figures": [],
  "limitations": "Sem anotação de domínios; PC1 é proxy; não testa a tese específica da entrada 31",
  "protocol": {
    "data": [{"name": "GSM8885044 matrix 10kb", "source": "D1"}],
    "inputs": "matriz texto 10kb, 6 arquivos",
    "method": "simetria, normalização, SVD, entropia",
    "outputs": "assimetria max, var PC1, entropia, Spearman réplicas",
    "test": "limiar a priori declarado no JSON de execução",
    "controls": "matrizes de embaralhamento / réplicas",
    "replicates": "2 condições x 2 réplicas por estrain"
  }
}
```

E, para o dataset: `{"label":"D1","name":"...","description":"...","accessions":[{"label":"SRR...","url":"...","note":"..."}],"table":null}`.

Regra: se `protocol.data` remete a um `D` que não existe no disco, o item é **não verificável** e deve ser marcado como tal (campo `limitations`).

### 4.5 Triagem final do que pode ser afirmado

- **Afirmável agora:** a arquitetura de projeção é compartilhada; a matriz q19 não é; posto 2 vs 19 produz q19 distintos (L1 0,7577; argmax 10 vs 17); o i5 usa `mu`=`maat_balance` e Sinthome com fallback; a VM tem gate 0,85 e Mesh464 368+96; o binário bio mede forma e determinismo, não biologia.
- **Não afirmável:** que q19 do i5 e da VM sejam a mesma grandeza; que `mu` do i5 seja o `Mu` do DKMS; que o encadeamento ChIP/Hi-C valide conjecturas específicas.
- **Bloqueado por dados:** MassSpec, GTEx/splicing, transposição em espécies não presentes, validação experimental das 4 *findings*.
- **Precisa de decisão do operador:** aceitar bridge HDF5/cool (Grupo 3) ou restringir o escopo a E. coli + ENCODE; e definir thresholds antes de rodar (Grupos 1-2), sob pena de p-hacking de surface.

---

## 5. Fechamento da auditoria (verdict)

1. **Fórmulas:** a montagem D12→D13/D15/D27 é idêntica; a projeção q19 é incompatível (posto 2 vs 19; kernels diferentes; normalizações 1e-10 vs 1e-12). Qualquer número q19 entre corpos é não comparable.
2. **Thresholds:** os únicos gate explícitos e verificáveis são os da VM (coverage 0,0/0,85; escalares 3,5/2,5; M-Lattice 1e-6/0,25/1e-12; pesos 0,5/0,3/0,2 e 0,4/0,35/0,25; recompensa 0,45/0,35/0,20). O i5 tem clamps por casa, aliases e um mapa D15 opcional/desligado; não há gate equivalente.
3. **Versões anteriores:** há divergências documentadas (q19/INRC, D27 Molecular vs Solar, D13 omitida, duas listas de 12 casas, D27 25D vs 27D) e um snapshot antigo com Q19 degenerado (V=0,0). O canônico não está localizado.
4. **Dados/fechamento:** Grupo 1 (ENCODE) e Grupo 2 (E. coli) fecham como medição de forma/reprodutibilidade; Grupo 3 fica atrás de um leitor HDF5; Grupos 4-6 estão bloqueados por ausência de dados ou por necessitarem wet-lab.
5. **Conjecturas:** 266/270 são conjecturas sem validação; as 4 com validação já são findings experimentais e não são reproduzíveis por estes dados. Derivações concretas existem para a classe Hi-C (Grupo 2) e como pipelines para MassSpec/splicing, mas só se tornam evidência com input real, thresholds pré-registrados e registro no schema (`E`/`D`), nunca como `V` sem experimento.

**Artefato desta auditoria:** este arquivo. Nenhuma modificação foi feita nos diretórios proibidos.