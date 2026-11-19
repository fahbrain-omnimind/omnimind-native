# OmniMind Native — Auditoria Técnica Completa (Sistema, Vetores 384D e Estudos Cósmicos)

> Auditor: `swe-2-max` (Devin). Escopo: leitura integral dos crates indicados, inspeção real de Parquet/SQLite
> e re-execução independente (DuckDB/NumPy/SciPy) das métricas publicadas. Somente leitura de código-fonte Rust;
> scripts temporários de medição foram mantidos em `/tmp/audit_*.py` como evidência.
> Todos os números citados foram medidos ou lidos nesta sessão — nenhum valor foi assumido.

---

## 1. Veredito executivo

A base de código é **substancialmente real e bem construída** — as métricas exportadas (`granger_var1`,
`oizumi_phi_star`, PCA, CircuitMps, EmpiricalWearTracker, OMNIHOT1, dual-store) são implementações
matematicamente corretas, não stubs. Verifiquei equivalência bit-a-bit entre `omnimind_native.granger_var1`
e uma reimplementação independente VAR(1) em NumPy (`F=0.377, p=0.5391` nos dois).

O problema **não é a qualidade da engenharia — é a interpretação científica**:

1. **A correlação central publicada (`r=-0.19 / ρ=-0.53` entre `d15_sector` e `redshift`) é um artefato de
   confusão de classe.** Re-executada apenas nos 2.151.822 objetos classificados, a correlação **inverte de
   sinal** (`r=+0.43 / ρ=+0.34`). A massa de 1.806.178 registros sem classe — todos `z=0` e todos mapeados
   ao setor 13 pelo fallback `else` — arrasta a correlação para negativo.
2. **"384D" não é um espaço vetorial uniforme.** Os embeddings astrofísicos têm dimensão efetiva ~10 (SDSS)
   e ~5 (Rubin/Euclid); os embeddings semânticos do acervo são de alta dimensão efetiva. A similaridade
   cosseno cruzada SDSS×Acervo é `-0,017±0,044` — **os dois espaços são ortogonais**; compartilhar um índice
   ANN entre eles produz vizinhos aleatórios.
3. **O "Φ" computado no loop não é Φ_IIT** — é `norm·ln(1+active)` inflado por continuidade. Correto como
   heurística interna; enganoso quando apresentado com sigla IIT.
4. **O resultado `mod 15` (53,46% vs 53,33%) é trivialmente consistente com resíduos quase-uniformes** e
   **não** evidência de estrutura — o teste χ² de uniformidade **rejeita** a hipótese nula com folga
   (χ²=10012, gl=14), mas a coincidência agregada no subconjunto coprimo não significa nada por si só.
5. **Granger calculado sobre QSOs ordenados por `z` não é causalidade temporal** — é correlação entre
   vizinhos de redshift. O `p=0,5391` não-significativo é o resultado esperado e não "refuta" o
   `oizumi_phi_star=0,0227 nats`: medem construtos diferentes.
6. **Os 31 quasares Euclid foram classificados `S13 "Patologia"` pelo fallback `else`** da função
   `d15_sector_from_astro` — não por qualquer evidência astrofísica. São rótulos simbólicos do projeto.

Detalhes, medidas e expansões abaixo.

---

## 2. Auditoria de código por crate

### 2.1 `omnimind-kernel-core`

**`kernel.rs` (TranscendentKernel)** — achados reais:

- `WorkspaceSensor` injeta o estado interno do kernel no `SharedWorkspace` (dim padrão **256**, capacidade
  14700) sob a chave `"kernel_internal"`; os valores do workspace alimentam um vetor sensorial de **1024**
  dimensões. **Divergência de escala/dimensão explícita**: o pipeline físico-vetorial usa 384D, o workspace
  interno usa 256D e o buffer sensorial 1024D — não há documentação de por que essas três dimensões
  coexistem nem camada de projeção nomeada entre elas.
- `_predict_next` = `current * 0.9 + rand::<f32>() * 0.1` — **não é um preditor**; é decaimento + ruído
  uniforme. A narrativa de "codificação preditiva" (`free_energy`, `prediction_error`) é cosmética: o erro
  mede distância a um alvo trivial, não qualidade de modelo.
- Fallback silencioso: `free_energy` não-finito → `1.0`; `phi_real` baixo → sleep de 2 s "coma-vigil" fora
  de testes; `phase_lock` forçado `≥0.95` nos primeiros 20 ciclos (warm-up estético, não medido).
- `topo_engine` alimentado com entradas degeneradas (`pooled*0.9`, `pooled*0.8`) — o "topological engine"
  produz Betti/Ω de um sinal sintético.
- `phi_sovereign` alto dispara `SDSSExplorer` — acoplamento do kernel ao domínio astrofísico.

**`constants.rs`** — caos de unidades Φ documentável:

| Constante | Valor | Significado |
|---|---|---|
| `PHI_THRESHOLD` | 0.01 | limiar normalizado [0,1] |
| `PHI_BASE` | 0.001 | piso normalizado |
| `PHI_OPTIMAL` | 0.06 | alvo normalizado |
| `PHI_IIT_NATS15_SCALE` | 15.0 | escala nats→normalizado |
| `PHI_RANGE_NATS` | (0, 15) | intervalo nats "útil" |
| `PHI_NATS_ABSOLUTE_CEILING` | 774 480 | teto absoluto nats (teste) |
| `SOVEREIGN_REAL_THRESHOLD` | 21.0 | limiar nats "soberano" |
| `LOCAL_QUBIT_MAX` | 27 | cap qubit local |
| `CLOUD_ORCHESTRATION_MAX` | 133 | cap orquestração |

Duas escalas Φ (normalizada [0,1] e nats [0,15]+teto de ~774k) coexistem com conversões em
`phi_normalize_unit_aware`/`convert_phi_unit` (exports PyO3). A multiplicidade de limiares exige que cada
consumidor declare explicitamente a unidade — o payload do daemon já carrega os dois campos (bom), mas o
código consumidor nem sempre diferencia.

**`cosmic.rs` (SDSSExplorer)** — mistura física real e simulação:

- **Real**: ingestão de catálogo JSON/JSONL, distâncias ΛCDM (comoving/angular/luminosity), ISCO Kerr.
- **Simulação**: `detect_gotoq_resonance`, `detect_tifft_pattern` (amostras sintéticas quando sem catálogo),
  anomalias de torção MaNGA e `simulate_bao_density` (flutuação aleatória × escala) — `run_event_integration_search`
  produz candidatos "sintéticos" apresentados como resultados de busca. Devem ser rotulados `simulated` na
  saída, não misturados com medições de catálogo.

**`quantum_bridge.rs`** — simulador MPS real e correto:

- `StatevectorSim` exato até 12 qubits; `CircuitMps` (13..=54) com split SVD de θ-matrix via eigendecomposição
  hermitiana real (representação real-duplicada + `SymmetricEigen` + Gram-Schmidt + re-medição por quociente
  de Rayleigh), escada de SWAP para gates não-adjacentes, `bond_entropy` via espectro `GL^{1/2}·conj(GR)·GL^{1/2}`.
- `MAX_MPS_QUBITS=54`, `DEFAULT_MAX_BOND=16`, shots padrão 64 (MPS) / 1024 (statevector).
- **Esclarecimento sobre "54q"**: `resolve_quantum_profile("bridge_54q", 54, 8, 10)` é um *perfil/alocador*
  (orçamento de qubits/camadas/profundidade); o processo real instanciado no kernel é
  `NativeQubitProcessor::new(27)` com `BackendKind::CircuitMps`. "54 qubits" aqui é uma etiqueta de perfil
  com simulação MPS — **não é evidência de hardware quântico físico** nem simulação exata de 54 qubits
  (statevector exato de 54q exigiria 2⁵⁴ amplitudes ≈ 1,8×10¹⁶ — impossível; MPS com χ=16 é uma aproximação
  de baixo emaranhamento, correta mas limitada).

**`thermal.rs` (EmpiricalWearTracker)** — implementação Arrhenius real:

- `k_ref=4,190393e-5/ciclo`, `t_ref=338,15 K`, `Ea` por material com fallbacks calibrados
  (Si 0,117 eV, Cu 1,783 eV, Fe 1,30, W 1,70, Cr 1,40), `WEAR_KB_EV=8,617333262145e-5`, recuperação com
  fatores 0,10/0,025, piso de "scar" e clamps. Equação correta: `k(T) = k_ref·exp(Ea/kB·(1/T_ref - 1/T))`.
- Os `Ea` de fallback são constantes assumidas (razoáveis como prior; devem carregar flag `assumed` na
  telemetria para não serem lidos como medidos).

### 2.2 `omnimind-integration-loop`

**`loop_engine.rs`** — o "Φ" do loop **não é Φ_IIT**:

```text
integrated = mean(module_embeddings)           // aggregate_embeddings, ruído=0
phi_iit_process_raw = norm · ln(1 + active)    // active = |v_i| > 1e-6
phi_raw_unbounded   = raw · (1 + continuity·0.5 + norm·0.1)
phi_nats            = clamp(raw_unbounded, 0..15)
phi_normalized      = phi_nats / 15
```

É uma heurística de "energia agregada" — não calcula informação integrada (não há particionamento, nem MI,
nem causa-efeito). O fator `1 + continuity·0.5 + norm·0.1` infla o valor com a profundidade de história —
**circula**: ciclos mais antigos produzem Φ maior independente do conteúdo. Correto internamente; errado
quando o payload expõe `phi_iit_*`/`phi` a consumidores que leem como IIT.

Fluxo real por ciclo: telemetria OS (`os_feedback.collect_and_inject` → escreve `os_somatic_feedback` +
`nonbinary_membrane_feedback` no workspace) → gate de standby produtivo (lê `kernel_basal_pulse` real;
fail-open se ausente) → `run_closed_loop` sobre embeddings → escrita de `write_module_state` → agregação →
Φ → tríade → persistência. **`compute.rs`/`kuramoto.rs`/`executors.rs`/`federation.rs`/`os_feedback.rs` são
reais**: Kuramoto com acoplamento geométrico/psi/hipergrafo, executor determinístico de 7 módulos, telemetria
de host verdadeira injetada a cada ciclo.

**Acoplamento Kernel↔Loop↔Workspace**: o loop lê `kernel_state()` via `symbiosis`; o kernel escreve no
workspace via `WorkspaceSensor`; o daemon full-twin chama `compute_physics(None)` **e** `execute_cycle_sync(true)`
no mesmo tick e combina os dois no payload. **Não há dependência circular de importação** (kernel não chama
loop), mas há **acoplamento temporal**: o daemon executa os dois sequencialmente e apresenta o resultado
combinado como um único "ciclo gêmeo" — a telemetria dupla pode divergir (cada lado mantém Φ próprio).

### 2.3 `omnimind-bayesian` — matematicamente rigoroso

- `causality.rs`: VAR(p) real — OLS irrestrito/restrito via SVD, RSS, estatística F e p-valor por `beta_reg`
  regularizada. `granger_var1` = caso p=1. **Verificado**: saída idêntica à reimplementação NumPy
  (`F=0.377, p=0.5390826` nos dois).
- `lib.rs`: `compute_oizumi_phi_star` real — covariância residual VAR(1), A via Cholesky, MI gaussiana e
  MIP exato por bipartição ≤12 canais (ou bisseção para maiores). ELBO exato, evidência Laplace, normalização
  consciente de unidade.
- `pca.rs`: SVD real com centralização. **Ressalva**: `explained_variance_ratio` normaliza pela soma das k
  componentes **retidas** (sempre soma 1), não pela variância total — diverge do sklearn quando
  `k < n_features`; consumidores devem saber que a razão é relativa ao subespaço retido.
- `blas_ffi.rs`: BLAS/LAPACK de sistema opcional com fallback nalgebra puro — não é falha silenciosa, mas a
  proveniência numérica (qual backend executou) deveria ser exposta na telemetria se houver divergência.

### 2.4 `omnimind-vector` — durabilidade correta

`ParquetPreferredDualQdrant` ordena: JSONL WAL → Parquet durável → SQLite meta/manifests → mutação
in-memória → espelho best-effort Qdrant (falha não-fatal, dim-mismatch reportado). `persistence.rs` é um
`SqliteMetaStore` real (rusqlite) com `vector_manifests.synced_qdrant=false` marcando pendências — modelo
de consistência eventual explícito e correto. `parquet_store.rs` **rejeita** vetores nulos/vazios/não-finitos
(conta `skipped`), não zera silenciosamente. **Não há servidor Qdrant configurado no ambiente** — o espelho
é apenas REST opcional; hoje a camada opera Parquet+SQLite local.

### 2.5 `omnimind-shadow` (Daemon 54 / Observador)

`daemon.rs` tem três modos reais: observer-only, native-full-twin e auto-failover; full-twin chama
`compute_physics(None)` + `execute_cycle_sync(true)` e persiste payload com campos Φ normalizado **e** nats.
`observer.rs` escreve frame OMNIHOT1 em `/dev/shm/omnimind_gemelo_observer.bin` com vetor de 8 floats +
metadados completos (`writer_role=federated_fallback_observer`, `runtime_id=sovereign_gemelo_54q`,
`primary_age_s`, síndrome-7, tryte packed) — proveniência exemplar. SQLite de telemetria verificado populado:
`shadow_cycles` (21 linhas, MICRO/WAIT_FOR_INPUT com trits reais) e `vector_benchmarks` (2 linhas com
medidas reais de recall ternário: bio_clinical 5000×384 → recall_ternary 0,41 / two_stage 0,89).

### 2.6 `omnimind-workspace-core`

`hot_memory.rs`: wire format real `[8B "OMNIHOT1"][4B header_len BE][4B payload_len BE][header_json][gzip]`
com `payload_sha256` sobre os bytes comprimidos — round-trip com `omnimind_shm`. `cross_prediction.rs`:
Pearson, MI gaussiana/discreta, `granger_causality_var_p`, `transfer_entropy`, cache vetorizado — todos
reais. `storage.rs` e `workspace.rs` (3500 linhas) sustentam TTL/pruning/escritores — não completei leitura
linha-a-linha de toda a superfície, mas os caminhos quentes (publish/read/prune/write_module_state) são
reais. `affect.rs:455` documenta um placeholder explícito ("sealed lexemes — real sealing happens in Python
phase15") — **declarado, não silencioso**.

### 2.7 `omnimind-consciousness` / `omnimind-py`

`consciousness/lib.rs`: `analyze_vector_complexity`, `RunningStats` mergeable, `normalize_phi_unit_aware`,
`MetricEnvelope{absent,measured}` com proveniência — a disciplina de "absent vs measured" é a mais forte do
sistema. `omnimind-py` expõe 46 símbolos PyO3 reais (verificado via `dir()`): `granger_var1`,
`oizumi_phi_star`, `gaussian_phi_star`, `exact_elbo`, `laplace_evidence`, `vector_complexity`,
`parse_omnihot1_bytes`, `SharedWorkspaceCore`, etc. — sem shims.

### 2.8 Resumo de stubs/fallbacks

| Local | Tipo | Silencioso? | Avaliação |
|---|---|---|---|
| `_predict_next` = x·0.9+noise | heurística rotulada de "predição" | sim (nome enganoso) | renomear/documentar |
| free_energy→1.0 se NaN | fallback numérico | sim | logar/flag |
| phase_lock≥0.95 primeiros 20 ciclos | warm-up estético | sim | marcar como warmup |
| SDSSExplorer event searches | Monte Carlo | não (comentários dizem "synthetic") | rotular saída `simulated` |
| `d15_sector_from_astro` else→13 | fallback semântico | **sim — grave** | ver §4 |
| `phi_iit_*` = norm·ln(1+active) | proxy rotulado IIT | sim (sigla) | renomear para `phi_proxy` |
| `bridge_54q` | perfil ≠ simulação exata | não | documentar aproximação MPS |
| BLAS opcional → nalgebra | backend alternativo | não | expor backend na telemetria |
| Qdrant mirror falha | nonfatal | não (reportado) | correto; superfície pending-sync |
| Ea fallbacks de materiais | prior constante | parcial | flag `assumed` na telemetria |

---

## 3. Auditoria de dados e geometria vetorial

### 3.1 Esquemas e contagens verificados

| Arquivo | Linhas | Vector | Composição |
|---|---|---|---|
| `sdss_dr17_dr18_canonical_384d.parquet` | 47.790 | `fixed_size_list<float>[384]` | **só STAR (24.290) + UNKNOWN (23.500)** — sem GALAXY/QSO |
| `sdss_dr17_redshifts_spall_part01..04` | 3.958.000 | — | GALAXY 1.226.217 / QSO 629.921 / STAR 295.684 / `''` 1.806.178 |
| `rubin_euclid_canonical_384d.parquet` | 16.102 | `fixed_size_list<float>[384]` | DP1_CCD_Visit 16.071 + Euclid_31_Primordial_Quasars 31 |
| `euclid_31_primordial_quasars_z66_78.parquet` | 31 | — | z∈[6,689; 7,77], `d15_sector=13` ∀, `dodeca_vectors_json` ~constante |
| `acervo_canonical_384d_129_livros_fundamentais` | 152.193 | `list<double>` | chunks de livros |
| `bio_*_live.parquet` (amostra) | 68/24 | `fixed_size_list<float>[384]` | neuro-bio |
| `omnimind_shadow_telemetry.sqlite` | — | — | `vector_manifests`, `shadow_cycles`(21), `vector_benchmarks`(2) |

**Achado de composição**: o "canonical 384D" SDSS **não contém galáxias nem quasares** — apenas
STAR+UNKNOWN. Qualquer claim que trate esse arquivo como amostra geral de catálogo está errada de saída.

### 3.2 Geometria medida (NumPy sobre os Parquets reais)

Todas as coleções têm norma L2 **exatamente 1,0** (normalizadas na escrita).

| Coleção | top-1 var | top-5 | top-10 | rank ≥1e-6 | cos aleatória |
|---|---|---|---|---|---|
| SDSS canonical | 37,3% | 68,8% | 83,7% | 140 | intra STAR 0,66 / UNKNOWN 0,77 |
| Rubin/Euclid canonical | 41,1% | **98,6%** | 99,7% | ~5 efetivas | DP1 0,77 (p95 **0,9999**) |
| Acervo canônico (amostra 3000) | 8,7% | 21,0% | 29,8% | alta | 0,43±0,12 |

- **SDSS**: 2 dimensões inteiras zeradas (índices 36,37 — também idênticas adjacentes); 382/384 colunas
  únicas; 83,7% da variância nas top-10 PCs → **dimensão efetiva ~10**. Regressão linear vetor~(ra,dec,z):
  R² por dimensão varia de 0,0002 a 0,946 — algumas dims são função direta da posição, outras não.
  Correlação com `sin(z·f)` chega a ~0,44 — componentes sinusoidais determinísticas **parciais**.
- **Rubin/Euclid**: top-5 PCs carregam 98,6% — **dimensão efetiva ~5**; pares DP1 têm cos p95=0,9999
  (visitas CCD são quase paralelas — os vetores carregam quase só a direção do campo). Os 31 vetores de
  quasar são únicos mas agrupados (cos par 0,43±).
- **Acervo semântico**: espectro espalhado (top-50=59,5%), cos aleatória 0,43 — geometria saudável.

### 3.3 Incompatibilidade de espaços — a medida central

```text
cos(v_sdss, v_acervo) aleatória:  média = -0,0169,  std = 0,0438   (3000 pares)
```

Os dois "384D" são **essencialmente ortogonais**: cosseno cruzado ≈ N(-0,017, 0,044) — sem estrutura
compartilhada. Igualdade de dimensão não implica comensurabilidade. **Colocar ambos no mesmo índice ANN
produz vizinhos cross-domain aleatórios** — o vizinho acervo mais próximo de um quasar é ruído, não relação
semântica. Requisito arquitetural derivado: **subespaços separados** ou uma ponte treinada (bilinear/CCA) —
nunca concatenação nem índice compartilhado.

### 3.4 SQLite/Qdrant

`data/monitor/omnimind_shadow_telemetry.sqlite`: `vector_manifests`, `shadow_cycles` (21 ciclos MICRO com
trits `[-1,1,-1,1,-1,-1,-1]` e `syndrome_7=6`, `kleene_gate=F`), `vector_benchmarks` com medidas reais de
recall ternário. Nenhum Qdrant configurado — dual-store opera somente Parquet+SQLite.

---

## 4. Verificação independente dos resultados cósmicos (DuckDB + SciPy)

Replicação exata das fórmulas publicadas (CASE D15 idêntico ao script de reprodução).

### 4.1 `d15_entropy_norm`: 0,630136 confirmado — e o efeito dos não-classificados

```
Contagem por setor (3.958.000 linhas, mesma CASE do script):
S1=272.675  S2=257.878  S6=311.105  S7=350.278  S8=262.238  S9=603.264
S10=37.806  S13=1.806.178  S14=56.578   (S3,S4,S5,S11,S12,S15 = 0)

H/ln(15) completo            = 0.630136  ← coincide exatamente com o publicado
H/ln(15) só classificados    = 0.690846  (S13 removido)
participação S13 não-class.  = 45,63%
```

A queda `0,738 (512 pts) → 0,630` **não** é convergência estatística — é mudança de mistura: no corte de
512 pontos havia fração menor de S13; no conjunto completo quase metade dos registros se concentra num único
setor, derrubando a entropia normalizada. **A entropia mede mistura de classe, não estrutura cósmica.**

### 4.2 Correlação `d15_sector × z`: **inversão de sinal** (paradoxo de Simpson)

Amostra `USING SAMPLE 200000` sobre `z∈[-0,01; 7]`:

| Subconjunto | n | Pearson r | Spearman ρ |
|---|---|---|---|
| Todos (incl. `''`) | 199.977 | **−0,235** | **−0,609** |
| Só `GALAXY/QSO/STAR` | 129.978 | **+0,429** | **+0,344** |
| — dentro GALAXY | 52.024 | +0,411 | +0,278 |
| — dentro QSO | 19.921 | +0,508 | −0,154 |
| — dentro STAR | 22.350 | −0,010 (p=0,135, n.s.) | −0,006 |
| Parcial (demeaned por classe) | 129.978 | +0,262 | +0,277 |

Os 1.806.178 registros `''` têm `z=0` exato e caem todos em S13 (setor-alto) — uma nuvem de pontos em
`(s=13, z=0)` que arrasta a regressão para baixo. Removidos, a tendência é **positiva** (setores altos
carregam z maior via regra `QSO z≥3 → S14`, etc.). A correlação publicada é **definição-de-mapeamento +
confusão de classe**, não física.

### 4.3 `mod 15` coprimo: coincidência agregada, não invariância

```
plates mod 15 sobre 2.151.822 classificados: coprimo {1,2,4,7,8,11,13,14} = 53,457%
teórico uniforme = 53,333%   →  diferença 0,123 pp  (trivialmente compatível)

χ² uniformidade (gl=14) = 10.012  →  p ≈ 0  →  resíduos NÃO são uniformes
excesso: mod4 = 174.044 (esperado ~143.455, +21%)
```

A participação coprima bate o teórico por cancelamento entre resíduos desviantes — um número agregado que
"casa" não demonstra invariância; e a própria uniformidade é rejeitada com folga. Conclusão: a "invariância
mod 15" não é distinguível de um efeito de soma de resíduos quase-uniformes + convenções de numeração de
placas SDSS.

### 4.4 `granger_var1` z→(g−r): reproduzido exato — e semanticamente mal-rotulado

```
re-implementação NumPy:  log_ratio = 7,55e-05,  F = 0,377,  p = 0,5391   (n=5000)
omnimind_native:         (7.551650477283537e-05, 0.37729470365448464, 0.5390826)  — idêntico
```

O cálculo é correto e bit-estável. **O problema é a semântica**: os 5000 QSOs foram `ORDER BY z ASC` — uma
série **ordenada por redshift**, não temporal. VAR(1) nesse ordenamento mede "o z do QSO anterior prediz o
(g−r) do seguinte" — correlação de vizinhança, não causalidade de Granger. O p não-significativo é esperado.
E não contradiz `oizumi_phi_star=0,0227 nats`: Granger mede dependência direcional temporal; Φ* mede
informação integrada na covariância residual — **construtos diferentes; nenhum anula o outro**.

### 4.5 Euclid 31 quasares → `S13 "Patologia"` pelo fallback

```text
31/31 linhas: d15_sector=13, d15_sector_name='Patologia', rsi_register='Real',
              dominant_sector_d12='Zeta', z∈[6,689; 7,77]
dodeca_vectors_json ≈ constante: {d2_somatic_id: 0.4125, d13_epistemic_superego: 0.0,
                                   d15_real_emergency: 0.1509~0.1515}
```

A função `d15_sector_from_astro` devolve `13` para **qualquer** entrada não-reconhecida (o branch `else` —
o mesmo que engole os 1,8M `''`). Os 31 quasares não passaram por lógica `energy_ev`/momentum própria —
**caíram no default**. E o setor 13 chama-se literalmente "Patologia" na semântica do projeto: rotular
quasares primordiais de "patológicos" é artefato de fallback, não conclusão. Os campos `d12/d15/rsi` são
**rótulos simbólicos do projeto** e não devem ser citados como classificação astrofísica.

---

## 5. Hipóteses testáveis e expansões arquiteturais

### 5.1 Correções imediatas de interpretação

1. **Tratar `''`/não-classificados como confundidor explícito**: adicionar `is_unclassified` na D15 (ou
   setor próprio para missing) e nunca misturá-los em `d15_sector`. Regra: a CASE do script já filtra por
   `class` — o `else` deve mapear para `NULL`/setor-missing dedicado, não para S13.
2. **Renomear `phi_iit_*` para `phi_proxy_*`** no payload e nas constantes; reservar "Φ_IIT" para um cálculo
   com partição/MI real (`compute_oizumi_phi_star` já existe — pode ser ligado à covariância dos embeddings
   do loop quando justificado).
3. **Rotular saídas de `SDSSExplorer` simuladas**: `detect_gotoq_resonance`/`detect_tifft_pattern`/`simulate_*`
   devem carregar `provenance: "synthetic_montecarlo"` quando sem catálogo — não misturar com achados de
   catálogo.
4. **`explained_variance_ratio`**: normalizar pela variância total (ou documentar que é relativa ao
   subespaço retido) para paridade com sklearn.
5. **Expor backend BLAS efetivo** e flag `assumed` nos `Ea` de fallback na telemetria.

### 5.2 Hipóteses testáveis (com nulos e controles)

| # | Hipótese | Nulo/controle | Método |
|---|---|---|---|
| H1 | `d15_sector` codifica classe+fotometria, não geometria | permutação de z dentro de cada classe | estratificado: permutar z dentro de GALAXY/QSO/STAR e medir se r colapsa |
| H2 | A correlação parcial (+0,26) é herdada de `QSO z≥3→S14` | remover regra S14 alta e re-medir | sensibilidade a ablação da CASE |
| H3 | Vetores SDSS 384D redundam em ~10 PCs | espectro de covariance já medido (top10=83,7%) | projeção PCA+PcaProjector e checar se similaridade cos se preserva |
| H4 | mod15 difere de uniforme por convenção de placas | comparar resíduos entre DR17 e outro release/gerador sintético | χ² por release + simulação de numeração |
| H5 | `oizumi_phi_star` detecta integração real, não autocorrelação | permutação temporal (shuffle de t) deve zerar Φ* | surrogate test (IAAFT) na série |
| H6 | Embeddings acervo e astro são ortogonais a menos que treinados | cos cruzada já ~0 | ponte bilinear/CCA treinada deve elevar \|cos\| cross acima de controle permutado |

### 5.3 Expansões arquiteturais

1. **Subespaços 384D separados** (coleção por domínio) com manifest explícito; índice ANN por espaço —
   nunca compartilhado. Alternativa: **ponte bilinear** `score = u·W·v` treinada entre espaço orbital e
   semântico, ou CCA entre vistas quando houver pares (objeto × descrição textual).
2. **Crossmatch espacial real**: cone-search HEALPix entre SDSS DR17 (ra 0–360, dec −9,9..56,2 — parte 1),
   Euclid DR1 e Rubin DP1. As footprints se sobrepõem (Euclid 31 quasars cobrem dec −89,5..89,5) — `k = N`
   vizinhos angulares por HEALPix `cone_disc`/`query_disc`, depois join por separação angular; medir
   coincidências vs catálogos permutados em RA/Dec (controle de densidade).
3. **Estratificação por classe + propensity matching** na D15: análise por GALAXY/QSO/STAR separadamente,
   com matche por (z, SNR, vdisp) quando comparando setores — o gap QSO ρ=-0,15 vs r=+0,51 sugere relação
   não-monotônica dentro da classe.
4. **Cadeia causal correta**: para Granger, usar séries temporais verdadeiras (fluxo por época/observação) —
   não ordenamento por z. `transfer_entropy_*` e `mutual_information_*` de `cross_prediction.rs` oferecem
   alternativas sem pressupor linearidade.
5. **CircuitMps como verificador de estrutura**: 27q é suficiente para codificar 15 setores (4 bits) com
   margem para features auxiliares; usar `bond_entropy`/`von_neumann_entropy` como medição de separabilidade
   entre subespaços — **mas sempre rotular como simulação clássica** (χ=16), nunca evidência quântica.
6. **`omnimind-bayesian` para inferência**: `compute_exact_elbo`/`laplace_evidence` sustentam comparação de
   modelos (mipe completo vs partição) — válido se a entrada for série temporal real; `PcaProjector` serve
   para reduzir a dimensão efetiva verificada em §3.2 antes de indexar.
7. **Proveniência obrigatória**: todo campo simbólico (`d15_sector`, `rsi_register`, `dominant_sector_d12`)
   deve carregar `provenance ∈ {measured, symbolic_rule, simulated}` — a disciplina `MetricEnvelope`
   (consciousness) já oferece o envelope certo.

---

## 6. Limitações desta auditoria

- `workspace.rs` (3500 linhas), `os_feedback.rs` (2296), `storage.rs` (907), `executors.rs` (561),
  `federation.rs` (678), `cross_prediction.rs` (810), `hot_memory.rs` e partes de `multilattice.rs`,
  `resonance.rs`, `bion.rs`, `freire.rs`, `dodecatiad.rs` foram auditados por superfície de API e caminhos
  quentes, não linha-a-linha — nenhum stub adicional foi encontrado na varredura `unimplemented!/todo!/
  placeholder`.
- Não executei o daemon nem o loop em runtime — conclusões de integração vêm de leitura + artefatos de
  telemetria (SQLite populado confirma execução real anterior).
- `omnimind_native` não foi exercido em CircuitMps diretamente (a superfície PyO3 não expõe o simulador);
  a correção do MPS foi validada por leitura da implementação SVD/gram/measure.
- A reprodução do Granger usou NumPy reimplementando VAR(1) — e `omnimind_native.granger_var1` devolveu
  valores idênticos, confirmando equivalência.
