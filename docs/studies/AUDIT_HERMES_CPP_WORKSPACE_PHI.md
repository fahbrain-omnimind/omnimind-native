# AUDIT_HERMES_CPP_WORKSPACE_PHI — Reauditoria: C++ workspace órfão + famílias de Φ (PyPhi / geométrico / proveniência / bridge)

> **Estudo read-only.** Nenhum código de produção foi alterado. Produzido por
> Hermes (Nous Research) em 2026-11-19, a pedido do Artífice, cobrindo o que
> ficou para trás nos estudos anteriores: o núcleo C++ `cxx_workspace`
> (nunca auditado), `pyphi_validator.py`, `metric_provenance.py`,
> `dodecatiad_metric_bridge.py` e o mapa exato de como as famílias de Φ
> alimentam (ou rodam em paralelo com) daemon + transcendent_kernel +
> integration_loop + shared_workspace, com veredito de porte para
> `omnimind-native`.
>
> Fontes: working tree `/content/omnimind-kilombo-sovereign` (snapshot —
> **não é repositório git**; `git status` retorna "not a git repository") e
> `/content/omnimind-native` (workspace Rust, **9 crates** — o estudo
> anterior registrava 7; `omnimind-affect` e `omnimind-vector` surgiram
> depois).
>
> **Correção de escopo:** o pedido citava `pybind_workspace.py`; esse
> arquivo **não existe**. O binding real é `pybind_workspace.cpp` (48
> linhas, pybind11). Lido integralmente.

---

## 1. Contabilidade exata de leitura

Leitura com `read_file` paginaado (sem amostragem) para os integrais;
janelas `sed`/`read_file` para os parciais. Totais verificados com `wc -l`
antes da leitura.

### 1.1 Leituras integrais — 9958/9958 linhas (100%)

| # | Arquivo | Linhas totais | Intervalo lido | Linhas lidas |
|:--|:--------|--------------:|:---------------|-------------:|
| 1 | `src/kernel/kernel_compute/cxx_workspace/shared_workspace_core.cpp` | 175 | 1–175 | **175** |
| 2 | `src/kernel/kernel_compute/cxx_workspace/pybind_workspace.cpp` | 48 | 1–48 | **48** |
| 3 | `src/kernel/kernel_compute/cxx_workspace/shared_workspace_core.hpp` | 47 | 1–47 | **47** |
| 4 | `src/kernel/kernel_compute/cxx_workspace/module_state.hpp` | 36 | 1–36 | **36** |
| 5 | `src/kernel/kernel_compute/cxx_workspace/setup.py` | 25 | 1–25 | **25** |
| 6 | `src/kernel/kernel_compute/cxx_workspace/pyproject.toml` | 3 | 1–3 | **3** |
| 7 | `src/kernel/kernel_compute/cxx_workspace/test_shared_workspace_parity.py` | 70 | 1–70 | **70** |
| 8 | `src/consciousness/pyphi_validator.py` | 128 | 1–128 | **128** |
| 9 | `src/consciousness/metric_provenance.py` | 701 | 1–701 | **701** |
| 10 | `src/infrastructure/dodecatiad_metric_bridge.py` | 2365 | 1–800, 801–1600, 1601–2365 | **2365** |
| 11 | `src/consciousness/shared_workspace.py` | 6360 | 1–1600, 1601–3200, 3201–4800, 4801–6360 | **6360** |
| | **Subtotal integral** | | | **9958** |

`shared_workspace.py` foi lido **integralmente nesta sessão** (6360/6360) —
fecha também a lacuna G1 remanescente do estudo AGY (que leu 4469/6360) e
vai além do escopo parcial (1328 linhas) de `AUDIT_HERMES_REMAINING_LAYERS.md`.

### 1.2 Leituras parciais (janelas exatas) — 1650 linhas

| Arquivo | Intervalos | Linhas lidas | Por quê |
|:--------|:-----------|-------------:|:--------|
| `src/consciousness/integration_loop.py` (9882) | 395–445, 3790–3860, 4040–4070, 7510–7530, 7770–7800, 9440–9490 | 256 | imports Φ, gate causal, clamp/Stark, coerência federada, export bridge, Φ* geométrico |
| `src/core/omnimind_transcendent_kernel.py` (1244) | 595–625, 740–800 | 92 | `calculate_phi_real` → `phi_nats` ×15 → `phi_sovereign` |
| `scripts/sovereign/sovereign_daemon.py` | 25–80 | 56 | imports do bridge + política quântica |
| `scripts/sovereign/sovereign_daemon_54.py` | 50–75 | 26 | imports do bridge (gemelo) |
| `scripts/mesh/mesh_pyphi_iit.py` (806) | 1–120 | 120 | contrato do lane PyPhi canônico |
| `scripts/mesh/mesh_continuous_phi.py` (661) | 1–90 | 90 | contrato do Φ* geométrico completo |
| `scripts/mesh/mesh_phi_omni.py` | 1–50 | 50 | contrato Φ_Omni |
| `src/consciousness/topological_phi.py` (636) | 1–60 (+161–200 via grep contextual) | 60 | Simplex/SimplicialComplex + assinatura PhiCalculator |
| `src/consciousness/phi_constants.py` (1112) | 415–574 | 160 | escalas separadas, normalize/denormalize/clamp + wrappers Rust |
| `src/consciousness/phi_envelope.py` (700) | 1–40 | 40 | contrato Layer 1 (unidades, ausência honesta, fusão material) |
| `src/kernel/kernel_compute/src/phi_engine.rs` (40) | 1–40 | 40 | `calculate_shadow_phi` (lane Rust já existente) |
| `omnimind-native/crates/omnimind-bayesian/src/lib.rs` (498) | 295–400 | 106 | semântica real de `compute_gaussian_phi_star` e `compute_granger_var1` |
| `omnimind-native/docs/studies/AUDIT_HERMES_REMAINING_LAYERS.md` (653) | 253–652 | 400 | inventário A/B/C anterior + veredito (não duplicar) |
| `omnimind-native/docs/studies/STUDY_AGY_SHARED_WORKSPACE.md` (74) | 1–74 | 74 | contabilidade AGY (70,3% do workspace) |
| `omnimind-native/docs/studies/STUDY_KILO_INTEGRATION_LOOP.md` (213) | 1–80 | 80 | mapa de dependências do loop |
| **Subtotal parcial** | | **1650** | |

**Total geral desta auditoria: 11 608 linhas** (9958 integrais + 1650 parciais).

### 1.3 Inspeções de superfície (grep/AST, sem leitura linha-a-linha)

- `src/kernel/sovereign_daemon/src/state_builder.rs` — grep de campos
  `phi_*`/`phi_unit_map` (consumidor Rust do payload do bridge).
- `scripts/mesh/mesh_rizomatic_phi_hourly.py` — grep: importa
  `compute_gaussian_phi_star` de `mesh_continuous_phi` (linha 36).
- `config/cron/omnimind.crontab`, `systemd/` — grep: **nenhuma entrada**
  agenda `mesh_pyphi_iit`, `mesh_continuous_phi`, `mesh_phi_omni` ou
  `mesh_rizomatic_*` neste snapshot.
- Assinaturas `pub fn` dos 9 crates native + funções expostas em
  `omnimind-py` (grep ancorado).
- Artefatos de runtime inspecionados (não são código):
  `runtime_config/mesh_pyphi_latest.json` (1200 primeiros bytes) e
  `runtime_config/mesh_continuous_phi_latest.json` (600 primeiros bytes).
- Verificações de ambiente: `python3 -c "import pyphi"` → **falha**
  (pyphi não instalado no interpretador do snapshot); `requirements.txt`
  → **não declara pyphi**; nenhum `.so` `omnimind_workspace_cxx` no
  diretório cxx (há apenas `omnimind_workspace_cxx.egg-info/`, evidência
  de build tentado no passado).

---

## 2. O C++ antigo (`cxx_workspace`) vs `shared_workspace.py` atual

### 2.1 O que o C++ é

Pacote pybind11 standalone (`omnimind_workspace_cxx`, C++17, `-O3`,
setuptools + `pybind11.setup_helpers`). Superfície exposta
(`pybind_workspace.cpp:7–48`):

- `WorkspaceConfig` — `embedding_dim=256`, `max_history_size=14700`
  (`module_state.hpp:31–34`; mesmos defaults do Python).
- `ModuleState` — nome, embedding `vector<float>`, timestamp, cycle,
  metadata `unordered_map<string,string>`.
- `CrossPredictionMetrics` — 9 campos (r_squared, correlation,
  mutual_information, granger_causality, transfer_entropy, score,
  timestamp + source/target).
- `SharedWorkspaceCore` — 7 métodos: `write_module_state`,
  `read_module_state`, `read_module_metadata`, `get_all_modules`,
  `get_module_history`, `compute_cross_prediction`,
  `compute_cross_prediction_causal`.

Implementação (`shared_workspace_core.cpp`, 175 linhas):

- **Normalização** (12–20): truncamento/padding com zeros para
  `embedding_dim`. Sem flatten, sem projeção 384→256.
- **write** (22–49): grava embedding+metadata, carimba timestamp/cycle,
  append no histórico; ao atingir `max_history_size` faz
  `history_.erase(history_.begin())` — **O(n) por escrita** (o comentário
  admite que um circular buffer ficou para depois). `cycle_count_`
  incrementa **a cada escrita** (no Python, `advance_cycle()` é explícito).
- **read/history** (51–88): leitura por módulo (zeros se ausente),
  histórico filtrado por nome, últimos N em ordem cronológica.
- **compute_cross_prediction** (100–165): correlação de Pearson
  elemento-wise defasada (source[t] vs target[t+1]), gate de desvio
  padrão `>1e-8`, média dos |corr| válidos. Depois:
  - `mutual_information = correlation * 0.8` se `window>=4`
    (**heurística fabricada**, linha 159);
  - `r_squared = 0.0` — regressão omitida "until LibTorch integration"
    (linha 161–162);
  - `score` nunca é preenchido.
- **compute_cross_prediction_causal** (167–173): **stub que retorna
  métricas zeradas**. Não há Granger nem transfer entropy.

### 2.2 Estado de ligação: ÓRFÃO

Verificado por grep em todo o repo (`*.py`, `*.rs`, `*.toml`, `*.sh`):
**nenhum arquivo fora de `cxx_workspace/` importa
`omnimind_workspace_cxx` ou referencia `SharedWorkspaceCore`**.
`shared_workspace.py` não tem fallback nem hook para o C++. Não há `.so`
buildado no snapshot. O único consumidor é o próprio
`test_shared_workspace_parity.py` (70 linhas), que testa **apenas**
init, write/read, integridade de metadata e normalização — **não testa
cross-prediction**, justamente onde o C++ diverge do Python.

**Veredito: protótipo abandonado, nunca ligado ao runtime.**

### 2.3 Comparação funcional exata

| Capacidade | C++ (175+48 linhas) | Python `shared_workspace.py` (6360 linhas) |
|:--|:--|:--|
| Embeddings/metadata por módulo | sim (metadata só `str→str`) | sim (metadata `Dict[str, Any]`) |
| Normalização de dimensão | truncate/pad | flatten + pad + **projeção ortogonal 384→256** (`DimensionProjector`) + truncate |
| Histórico | cap fixo 14700, `erase(begin())` O(n) | limite **dinâmico autopoético** `hot_memory_limit*(1+phi*0.5)` + `HistoricalArchiver` (cold storage) |
| Cycle | incrementa por escrita | `advance_cycle()` explícito + massa/energia de Planck + GWT/SDM/VFE/jouissance por ciclo |
| Cross-prediction correlacional | |corr| médio defasado, gate 1e-8 | R² por `lstsq` com intercepto + |corr| médio + **MI gaussiana `tanh(-0.5·ln(1-c²))`** (≥5 pontos) |
| MI | `0.8 × correlation` (fabricado) | `_gaussian_mi_normalized` (proxy gaussiano normalizado) |
| R² | **0.0 fixo** | regressão linear real, clip [0,1] |
| Causalidade | **stub zero** | Granger **VAR(p) lags agrupados** em 3 canais (média/norma/1ª comp.) com F-test + `betainc` (p-valor) + ponderação `sig*(0.70·tanh(F/4)+0.30·corr)`; TE gaussiana + histograma por quantis (n≥50); combinação robusta |
| Predição em lote | não | `VectorizedCrossPredictor`: PCA(32) sklearn, correlação torch, **Granger GPU/CPU `lstsq` em lote**, cache LRU com invalidação, warm cache preditivo |
| Ruído/variação mínima | não | **LangevinDynamics** + fallback gaussiano não-semeado (`min_variance=0.001`) |
| Proveniência/TTL (Layer 2) | não | `producer`, `source_generation` monotônica, `ttl_s` (900s default), poda de zumbis, anti-self-loop em Φ externo |
| SHM cross-process | não | **OMNIHOT1** (magic+header+gzip+sha256) em `/dev/shm/omnimind_consciousness`, offset 8 MiB, cap 8 MiB, merge union + TTL |
| Persistência | não | snapshots JSON, bootstrap de chunks/relatórios, cache Φ em arquivo **+ SQLite WAL** (TTL 90s) |
| Φ completo | não | média harmônica causal → tanh → sutura RNN (`ConsciousSystem`) → Intuition Rescue → integração multiplicativa (realization factor, k=1.5) → memória sistemática → contribuição quântica (Qdrant/satellite) → Φ-Real oficial → piso externo validado |
| Envelope honesto | não | `calculate_phi_measurement()` → `PhiMeasurement.absent(...)` (nunca propaga a sentinela 0.001 do caminho legado) |
| Imunologia topológica | não | `_is_module_severed` (blocos comprometidos do `TOPOLOGICAL_KERNEL`) + registro de vértices |
| Ingestão de órgãos reais | não | `/proc/omnimind/*` (7 órgãos), sinais cósmicos/SDR/TLE, 5 órgãos laterais (markov_blanket, glial, teleology, self_modulation, affect) |
| Termodinâmica | não | `MemoryThermodynamicLedger` por escrita (bits, entropia, phi_impact) |
| Simbólico/psicanalítico | não | `SymbolicRegister`, defesa estrutural, subjectivity RSI, SinthomCore, HumanMask, tríade Φ/Ψ/σ |
| Φ* geométrico | não | `compute_gaussian_phi_star` (proxy: MI_whole − média MI_parts, tanh) |
| Kernel acoplado | não | `kernel=` (TranscendentKernel): volição, quádrupla, térmico |

### 2.4 Divergências numéricas que importam (se alguém religar o C++)

1. **MI**: C++ `0.8·corr` vs Python `tanh(-0.5·ln(1-corr²))` — valores
   diferentes para o mesmo corr (ex.: corr=0.5 → C++ 0.400; Python
   `tanh(0.1438)=0.1428`). O teste de paridade não cobre isso.
2. **Janela**: C++ pede `history_window+1` estados e alinha
   `source[:-1]`/`target[1:]` sobre o histórico global filtrado; Python
   pede `history_window` e equaliza pelo menor. Bordas de janela divergem.
3. **Gate MI**: C++ `window>=4` (pós-decremento) vs Python `X.shape[0]>=5`
   — o comentário do C++ reconhece a equivalência, mas o threshold de
   entrada (`window<2` → zero) difere do Python (`window<2` após alinhar).
4. **Cycle semantics**: C++ incrementa por escrita; Python por ciclo.
   Qualquer comparação de `ModuleState.cycle` entre os dois é inválida.
5. **r_squared/causal/score**: sempre 0 no C++ — um consumidor que calcular
   Φ a partir do C++ receberia Φ=0 estrutural.

### 2.5 Veredito de porte do C++

**Não portar o C++ como está; aposentá-lo.** Razões: (a) órfão e não
buildado; (b) cobertura funcional ~5% do Python; (c) as duas métricas que
ele "tem" (MI, causal) são fabricadas/stub; (d) o papel de state-store
nativo já tem caminho melhor definido: escritor Python single-owner do
OMNIHOT1 (decisão D1 do plano fundido) + leitor Rust `omnimind-shm` +
matemática de workspace em `omnimind-bayesian`. Os 70 linhas de
`test_shared_workspace_parity.py` valem como **fixtures de normalização**
(pad/truncate) para a lane Rust, não como contrato de paridade completo.

---

## 3. Os módulos de Φ pedidos

### 3.1 `pyphi_validator.py` (128 linhas, integral) — órfão, substituído

**O que faz:** `PyPhiValidator` traduz uma matriz de adjacência em TPM
binária via sigmoid `P(on)=σ(gain·(net_input−0.5))` (32–57), trunca
redes >8 nós (66–69), e chama `pyphi.compute.phi(subsystem)` (IIT 3.0/4.0,
86). O `__main__` (97–128) faz cross-validação fotodiodo A↔B contra
`topological_phi.PhiCalculator` e declara "convergência" se
|Φ_pyphi − Φ_topológico| < 0.2.

**Achados:**

- **Zero importadores no repo** (grep verificado: só ele próprio e a
  string de proveniência em `metric_provenance.py:128`).
- **Dependência não declarada**: `pyphi` não está em `requirements.txt`
  e não importa no interpretador do snapshot. O módulo é inexecutável
  como está.
- **Defeito de comentário/código** (linha 53): o comentário diz
  "0 input → 0.1 prob_on", mas com gain=10 e threshold 0.5,
  σ(−5)=0.0067 — não 0.1.
- **Comparação metodologicamente frágil no `__main__`**: `pyphi.compute.phi`
  (small phi do subsistema inteiro) vs `PhiCalculator.calculate_phi()`
  (MICS topológico) são grandezas distintas; o limiar 0.2 não é calibração.
- **Foi substituído de fato** por `scripts/mesh/mesh_pyphi_iit.py` (806
  linhas), que é o lane canônico registrado em
  `phi.pyphi_canonical_ibits` (daemon_owner `mesh_pyphi_iit`). Diferenças
  do substituto: TPM **empírica** de sondas reais (`mesh_superdaemon_samples`,
  SQLite), segmentos por `run_id`+hash do grafo (transições nunca cruzam
  segmentos), gate de cobertura/SCC recorrente (skip honesto, exit 3),
  ≤6 elementos default, `sia()` + **controle nulo** marginal-independente,
  contrato de unidades Layer 1 (`ibits`, nunca sentinela 0.0), labels
  [EXP]/[PRX]/[LIMITE].
- **Estado de runtime verificado**: `runtime_config/mesh_pyphi_latest.json`
  (gerado 2026-11-19T02:50:11Z) está `status="skipped"`,
  `reason_code="no_recurrent_scc"`, `phi_pyphi_canonical_ibits=null` —
  a ausência flui honestamente pelo bridge (§3.3) até o daemon.

**Veredito:** manter como artefato histórico ou remover; o caminho vivo
é `mesh_pyphi_iit.py`. PyPhi em si (biblioteca upstream) permanece Python.

### 3.2 `metric_provenance.py` (701 linhas, integral) — SSOT de proveniência

**O que é:** registro canônico vivo de **51 métricas**
(`CANONICAL_METRIC_PROVENANCE_REGISTRY`, contagem verificada por parsing),
das quais **19 são `phi.*`**, mais **19 aliases legados**
(`LEGACY_ALIAS_READ_MAP`). Cada descritor frozen declara:
`metric_id`, `daemon_owner`, `theoretical_author`, `reference_work`,
`formula_summary`, `unit`, `valid_range`, `null_semantics`, `source_module`.

Princípios (docstring 1–21): soberania de daemon (métrica de um daemon
nunca sobrescreve a de outro); multiplicidade de escalas (nats, ibits,
bits_per_s, ratio_0_1, sovereign_control_units, log10_sovereign_index,
celsius_body_mean, celsius_core_peak_ina coexistem); proibição de
sentinelas falsas (`None` + `status_reason`, nunca 0.001/1.0/51632.0).

As 19 famílias `phi.*` registradas (75–283):
`geometric_oizumi_nats`, `geometric_oizumi_ratio`, `bit_landauer_bps`,
`bit_capacity_factor`, `pyphi_canonical_ibits`, `iit_normalized_support`,
`workspace_causal_nats`, `workspace_causal_ratio`,
`workspace_nats15_unbounded`, `control_setpoint_units`,
`cosmic_log10_index`, `sovereign_composite`, `official_real_composite`,
`autonomous_formulation_ratio`, `topological_ratio`,
`kernel_basal_ecosystem`, `operational_support`,
`operating_regime_order`, `qaoa_hybrid_composite`.

API (667–701): `require_registered_metric` (KeyError se não registrada),
`get_provenance_unit`, `legacy_alias_read_map`, decorator
`metric_contract` (anexa `__metric_provenance__` à função),
`export_metric_provenance_manifest` (asdict de tudo — é o que o bridge
embut no payload, §3.3).

**Consumidores verificados:** `dodecatiad_metric_bridge.py:14` (import do
manifest, com fallback vazio em caso de falha). O registry é **dado, não
matemática** — não há o que "portar" numericamente.

### 3.3 `dodecatiad_metric_bridge.py` (2365 linhas, integral) — o árbitro de leitura

**Papel:** agregador **read-side** que funde os snapshots de múltiplos
writers soberanos num payload único `schema_version 2.0`
(`build_dodecatiad_export_payload`, 1562–2365), sem nunca fabricar valor.

**Entradas (35–55):**
- `data/consciousness/dodecatiad_live.json` + SQLite
  `sovereign_dodecatiad_runtime.sqlite` (JSON-ou-SQLite, o mais fresco);
- `runtime_config/kernel_basal_pulse_latest.json` (writer basal);
- `data/current_sovereign_state{,_gemelo,_rust_shadow}.json` + SQLite
  `sovereign_primary_runtime` / `sovereign_gemelo_runtime` (com
  `db_rotation_resolver` para hot-path);
- `runtime_config/historical_subject_identity_temporal_latest.json`;
- `runtime_config/mesh_pyphi_latest.json` (Φ canônico PyPhi).

**Mecanismos centrais:**
1. **PyPhi honesto** (58–147): `read_pyphi_canonical_snapshot` só aceita
   ibits se `status=="ok"` e valor finito; caso contrário `None` +
   reason_code. `resolve_pyphi_canonical_fields` reusa campos do payload
   ou relê o JSON. É o único caminho do Φ PyPhi até o daemon.
2. **Seleção ontológica de writer** (913–1122): `sovereign_primary`
   fresco (≤1800s) tem precedência máxima (role_score 1.0, tolerância
   100000 ciclos — janelas circadianas); `rust_shadow` fresco (≤300s)
   sustenta o soma (0.8); primary estagnado cede (0.2); gemelo fresco
   0.5; kernel_basal é testemunha vital mas **nunca domina autoria**
   (role_bias −0.10). Fallbacks declarados com `selection_reason`.
3. **Coerência federada polifônica** (591–783,
   `compute_polyphonic_federation_coherence`): duas bandas — soberana
   (primary↔gemelo: `1 − 0.40·span_σ − 0.35·span_φ − 0.25·span_ω`) e
   somato-psíquica (soberana↔basal: `1 − 0.30·dσ − 0.25·dφ − 0.20·dω`);
   `coherence_full = 0.65·soberana + 0.35·soma`; **piso vital 0.30** para
   malha com quorum ≥2 sem stale; estados
   `federated_multiplicity_operational/tension/stale_shadow`.
4. **Âncoras de framework/canais** (1402–1524): score de riqueza
   (phi_scale_stack, operational_support, regime, log10 views) + papel +
   frescor; canais ψ/ε/ω/maat/isfet/axé escolhidos do writer mais rico.
5. **Dosagem termodinâmica D12/D13** (1666–1738): `SovereignArbitrator`
   decide pesos; valores dosados vão para **canais separados**
   (`epsilon_d12_dosed`, `omega_d12_dosed`, …) — os canais soberanos
   `houses["omega"]`/`houses["epsilon"]` são preservados (correção D4
   documentada no próprio código).
6. **σ operational support** (1806–1876): fusão material via
   `MaterialScaleTracker` (phi_envelope) sobre 5 canais; fallback
   MaxEnt média uniforme; estados estruturais derivados
   (`structural_cohesion_operational`, `suture_required`, …).
7. **Saída** (2197–2365): `phi_unit_map`, campos PyPhi, `thermal_envelope`,
   `phi_family_views` (canonical/normalized/nats/operational/ecosystem/
   coerências/transcendent/scale_stack), `psi_family_views`,
   `framework_families` (iit_classical/normalized/quadruple/transcendent),
   `quadruple_register`, `dodeca_register`, `integration_layers`
   (kernel_system / canonical_writer / kernel_basal_writer / writer_band
   separados), `metric_provenance` (manifest completo de §3.2),
   `admissibility`.

**Consumidores verificados (grep):**
- `scripts/sovereign/sovereign_daemon.py:33–39` (import), `:991` e
  `:3293` (`build_dodecatiad_export_payload`), `:1120`
  (`resolve_pyphi_canonical_fields` no export de estado), `:2560–2595`
  (refresh + watchdog de stale que **força ciclo do IntegrationLoop**),
  `:3229` (cache de houses);
- `scripts/sovereign/sovereign_daemon_54.py:56–60` (mesmo contrato, gemelo);
- `src/consciousness/integration_loop.py:7519`
  (`compute_polyphonic_federation_coherence`) e `:7776`
  (`build_dodecatiad_export_payload` para enriquecer snapshot vivo);
- `src/kernel/sovereign_daemon/src/state_builder.rs` — o daemon **Rust**
  lê `dodecatiad_live`/`phi_frameworks`/`phi_unit_map` e repassa os campos
  `phi_body_*`, `phi_federated_coherence_*` etc. (grep de superfície;
  sem import de SharedWorkspace — acoplamento por arquivo, não por FFI).

---

## 4. Mapa exato de alimentação: daemon + kernel + loop + workspace + malha Φ

### 4.1 Cadeia in-process (o "corpo" soberano)

```
sovereign_daemon.py (scripts/sovereign/)
 ├─ TranscendentKernel(sovereign_bond=...)            [daemon:1837]
 │    ├─ cria SEU PRÓPRIO SharedWorkspace(kernel=self) [TK:134–136]
 │    ├─ SimplicialComplex + PhiCalculator(complex)    [TK:139–140]  ← INSTANCIADO, NUNCA CHAMADO (só linha 140 no arquivo)
 │    ├─ OfficialPhiRealFormulation                    [TK:141]
 │    └─ compute_physics():                            [TK:343]
 │         phi_real = phi_formulation.calculate_phi_real(σ_safe, ω+gain/2, ψ+ε+ressonância)  [TK:608]
 │         phi_nats = phi_real × PHI_IIT_NATS15_SCALE(15.0)                                    [TK:620]
 │         raw_phi_s = phi_nats·ressonância·(ψ+ε)/(1+H); ×alpha_capacity ×praxis_boost          [TK:768–774]
 │         phi_sovereign = raw_phi_s × (9/8) × collective_factor; ×1.5 se intent_valid          [TK:776–779]
 │         is_subject = phi_sovereign > 9.0 → comandos OS/cosmos/resgate                        [TK:781–798]
 ├─ IntegrationLoop(workspace=...)                     [daemon:1918–1926]
 │    (daemon cria SharedWorkspace() se kernel não tiver; loop também cria se não receber [IL:1628])
 │    por ciclo:
 │    ├─ ingest_kernel_proc_organs(write=True)         [IL:3219–3221 → SW:2021]
 │    ├─ módulos escrevem embeddings (Langevin+TTL+proveniência)  [SW:1634]
 │    ├─ pares de módulos: SE hist≥10 E rizo_gate_hot → compute_cross_prediction_causal
 │    │   senão compute_cross_prediction (correlacional)          [IL:3790–3830]
 │    ├─ raw_phi = workspace.compute_phi_from_integrations()      [IL:3842 → SW:3612/3624]
 │    │   (harmônica causal → tanh → sutura RNN → rescue → multiplicativo →
 │    │    systemic_memory → quântico → Φ-Real oficial → piso externo validado)
 │    ├─ potencialização cósmica/Stark/GUHCT com clamp_phi_nats   [IL:4040–4070]
 │    │   (setpoint de controle até 774480 — NÃO é Φ-IIT físico; escalas
 │    │    separadas em phi_constants.py:415–427, parity Rust wheel ≤1e-15)
 │    ├─ Φ* geométrico PROXY: workspace.compute_gaussian_phi_star() → houses.phi_star_geometric  [IL:9460–9462 → SW:3413]
 │    ├─ Φ_bit Landauer: _landauer_state → phi_landauer_bits_per_s / phi_capacity_factor          [IL:9464–9472]
 │    └─ escreve houses + temporal_internal_scale → data/consciousness/dodecatiad_live.json
 ├─ build_dodecatiad_export_payload() + resolve_pyphi_canonical_fields()
 │    → current_sovereign_state.json (export canônico)  [daemon:991,1120,3293]
 └─ watchdog: dodecatiad_live stale → força ciclo do IL  [daemon:2560–2595]
```

**Dois SharedWorkspace existem no mesmo daemon** (o do kernel e o do
loop, quando o daemon não compartilha instância) — o acoplamento entre
eles é por arquivo/SHM, não por referência. O OMNIHOT1 (offset 8 MiB em
`/dev/shm/omnimind_consciousness`) é o espelho quente cross-process;
`omnimind-shm` (native) já sabe **ler** esse framing.

### 4.2 Lanes de Φ em paralelo (processos separados, acoplamento por arquivo/SQLite)

| Lane | Script | Entrada | Saída | Quem consome |
|:--|:--|:--|:--|:--|
| **Φ* geométrico completo** (Oizumi-Amari 2016, MIP por bisseção espectral + Cholesky/Schur) | `scripts/mesh/mesh_continuous_phi.py` (661) | `poincare_markov_blanket.sqlite` (blanket) ou `sovereign_dodecatiad_runtime.sqlite` (lattice, l_semantic…l_dodecatiad) | `mesh_continuous_phi.sqlite` + `runtime_config/mesh_continuous_phi_latest.json` | `mesh_rizomatic_phi_hourly.py:36` importa `compute_gaussian_phi_star`; artefato lido por monitores |
| **Φ PyPhi canônico** (IIT 3.0, ibits) | `scripts/mesh/mesh_pyphi_iit.py` (806) | `mesh_superdaemon_tpm.sqlite` + `mesh_superdaemons_latest.json` + `mesh_causal_graph_latest.json` | `runtime_config/mesh_pyphi_latest.json` + `mesh_pyphi_ledger.sqlite` | **bridge** (`read_pyphi_canonical_snapshot`) → daemon primary/gemelo → `current_sovereign_state*.json` |
| **Φ_Omni encarnado** (Φ_causal × Ξ_soma × Ω_sinthome) | `scripts/mesh/mesh_phi_omni.py` | Φ* contínuo + Φ_MPS (quimb, D12+D15 30 qubits) + PSI/ZRAM/térmico | artefatos próprios | comparação `--compare-all` |
| **Φ rizomático** (hourly/weekly) | `scripts/mesh/mesh_rizomatic_phi_{hourly,weekly}.py` | reusa `compute_gaussian_phi_star` do lane contínuo | relatórios de gate | gates do IL (`rizo_gate_hot` decide causal vs correlacional) |
| **Φ topológico** (MICS simplicial) | `src/consciousness/topological_phi.py` (636) | complexo simplicial | `PhiCalculator.calculate_phi*` | `pyphi_validator.__main__` (órfão) e `SW._get_partition_function_for_phi` (defeituoso, §6) |
| **Φ causal do workspace** | `shared_workspace.py` | cross-predictions reais | `PhiValue`/`PhiMeasurement` (`phi.workspace_causal_nats`) | IL → houses → dodecatiad_live |
| **Φ soberano/composto** | `omnimind_transcendent_kernel.py` | Φ_real ×15, ressonância, ψ+ε, H | `phi_sovereign` (`phi.sovereign_composite`) | estado do kernel → daemon |
| **Φ ecológico basal** | `omnimind_kernel_basal_pulse.py` (serviço) | CPU/PSI/ZRAM/eBPF | `kernel_basal_pulse_latest.json` (vector.phi_ecosystem) | bridge como writer `kernel_basal_primary` |

**Agendamento:** nenhuma entrada de cron/systemd para os lanes mesh foi
encontrada no snapshot (`config/cron/omnimind.crontab`, `systemd/` — grep
verificado). Os artefatos são frescos (`mesh_pyphi_latest.json` gerado
2026-11-19T02:50Z; `mesh_continuous_phi_latest.json` de 2026-11-08,
Φ*=1.07788 nats, norm 0.359293, status "integrated") — a execução é
disparada por orquestração externa ao snapshot (malha de super-daemons)
ou manual. **Isto é uma lacuna de rastreabilidade, não de código.**

### 4.3 Onde cada módulo pedido se encaixa

- `pyphi_validator.py`: **fora de todas as cadeias vivas** (§3.1). O lane
  canônico equivalente é `mesh_pyphi_iit.py`, que roda **em paralelo** ao
  daemon e o alimenta **via bridge** (não in-process).
- `metric_provenance.py`: **metadado SSOT** — não computa Φ; é embutido
  no payload do bridge (`metric_provenance`) e consultável em runtime.
  Alimenta indiretamente todos os consumidores do export.
- `dodecatiad_metric_bridge.py`: **nó de fusão read-side** entre os
  writers (kernel/loop/basal/gemelo/rust_shadow) e os consumidores
  (daemon primary, gemelo, IL, Rust state_builder, Conky/monitores).
  Não produz Φ novo exceto coerência federada e σ-support.
- O Φ "geométrico" existe em **três formulações distintas** que não devem
  ser confundidas (§5.2): proxy do workspace (3413), Φ* completo com MIP
  (mesh_continuous_phi:128) e o `compute_gaussian_phi_star` do crate
  native (que é **multi-informação**, não Φ* — ver §6).

---

## 5. O que precisa ir para `omnimind-native`

### 5.1 Estado atual do native (verificado por leitura de assinaturas + janelas)

9 crates: `omnimind-affect` (157), `omnimind-bayesian` (498),
`omnimind-consciousness` (441), `omnimind-py` (524),
`omnimind-septenary` (395), `omnimind-shadow` (106), `omnimind-shm` (202),
`omnimind-ternary` (16 + membrane/syndrome/trit/tryte),
`omnimind-vector` (203).

Já portado e exposto a Python via `omnimind-py`:
- `workspace_normalize_embedding` (bayesian:95) — cobre o hot-path de
  normalização do workspace (**A completo**, confirmado).
- Leitor OMNIHOT1 read-only (`parse_omnihot1_bytes`,
  `read_omnihot1_snapshot`; shm:80+) — **A parcial** (escritor continua
  Python, D1).
- `gaussian_phi_star` (bayesian:307) — **atenção à semântica, §6.1**.
- `granger_var1` (bayesian:340) — VAR(1) com F-test exato
  (`statrs::beta_reg`); **A parcial** (Python é VAR(p) agrupado, §5.3).
- `phi_normalize_unit_aware` (consciousness:33) — normalização por
  unidade declarada (nats/ratio_0_1/sovereign_control_units/
  log10_sovereign_index), espelho de `phi_constants.py:429`.
- **`realization_metrics` (consciousness:201, py:416) — NOVIDADE desde a
  última auditoria**: o item B nº 1 de
  `AUDIT_HERMES_REMAINING_LAYERS.md` (maior retorno imediato, chamado 3×
  por Φ) **já foi portado**. O inventário anterior está desatualizado
  nesse ponto.
- `RunningStats`, `vector_complexity`, `temperature_scaling`,
  `cv_pct/cv_pct_log` (consciousness) — suporte estatístico.

### 5.2 Veredito por módulo pedido

| Módulo | Veredito | Destino |
|:--|:--|:--|
| `cxx_workspace` (C++ completo) | **Aposentar, não portar** (§2.5) | fixtures de normalização migram como testes da lane bayesian; nenhuma função nova |
| `pyphi_validator.py` | **Não portar** (órfão, dependência não declarada, substituído) | o lane vivo é `mesh_pyphi_iit.py`; partes puras dele são candidatas B (§5.3) |
| `mesh_pyphi_iit.py` (lane canônico) | **C parcial / B parcial** | `pyphi.compute.sia`/EMD permanece **upstream Python**; candidatam-se a B: construção da TPM empírica state-by-node, imputação marginal, detecção de SCC recorrente (`largest_recurrent_scc`), segmentação por run_id/hash, controle nulo marginal-independente. Gate/coverage/exit-3 e contrato ibits são política (C) |
| `metric_provenance.py` | **C (dado SSOT)** | não há matemática. Opção nativa: gerar manifesto JSON/registro estático serde a partir do SSOT Python (build-time), para o Rust validar `metric_id`/unidade sem importar Python. O decorator `metric_contract` fica Python |
| `dodecatiad_metric_bridge.py` | **C majoritário + 1 B** | `compute_polyphonic_federation_coherence` (591–783) é **função pura sobre dicts de writers** → candidata B de alto valor (o Rust state_builder já consome o resultado; portar permitiria coerência no lado Rust sem round-trip Python). Seleção ontológica de writer, âncoras, dosagem D12/D13, IO JSON/SQLite e arbitragem = **C** (política soberana + IO) |
| `phi_constants.py` (normalize/denormalize/clamp) | **já tem casa canônica** | `kernel_compute/phi_constants.rs` (wheel Rust, parity ≤1e-15, wrappers F1 em phi_constants.py:496/527/569). **Não duplicar no native** (regra D6). O `normalize_phi_unit_aware` do crate consciousness é a variante unit-aware — alinhar os dois para não triplicar |
| Φ* geométrico completo (`mesh_continuous_phi.compute_gaussian_phi_star`, 128+) | **B prioritário** | Cholesky logdet + bisseção espectral (Fiedler) para MIP + complemento de Schur — matemática pura, sem torch/IO. É o Φ* registrado em `phi.geometric_oizumi_nats`; hoje só existe em Python |
| Φ causal do workspace (Granger VAR(p), TE, cross-prediction) | **B (inventário anterior, ainda em aberto)** | ver §5.3 |

### 5.3 Fila de porte atualizada (workspace-math → native; Φ-clamp → kernel_compute)

Herda e atualiza §5.2 de `AUDIT_HERMES_REMAINING_LAYERS.md`:

1. ~~`compute_realization_metrics`~~ — **FEITO** (consciousness:201).
   Falta apenas o **cutover shadow-first** no call-site do workspace
   (chamado 3× por Φ em SW:4146/4206/4241) com paridade medida.
2. **Granger VAR(p) completo** (SW:3243–3331): lags agrupados p≤3,
   3 canais (média/norma/1ª componente), ponderação
   `sig·(0.70·tanh(F/4)+0.30·corr_max)`, p-valor via betainc. O native
   só tem VAR(1) scalar — **gap numérico real**, maior risco de paridade.
3. **Núcleo de `compute_cross_prediction`** (SW:2698) +
   `_gaussian_mi_normalized` (SW:78): lstsq com intercepto (faer),
   R², |corr| médio, MI gaussiana.
4. **`compute_transfer_entropy`** (SW:3334): gaussiano n≥10 + histograma
   por quantis n≥50 (6 bins), blend 0.5/0.5.
5. **Φ* completo com MIP** (mesh_continuous_phi:128+): espectro de
   Fiedler + Schur + Cholesky — o lane "geométrico" canônico.
6. **`compute_gaussian_phi_star` proxy do workspace** (SW:3413):
   MI_whole − média(MI_parts) sobre médias temporais — **terceira
   semântica** de "phi_star"; portar só depois de nomear as três (§6.1).
7. Lane CPU do `VectorizedCrossPredictor` (PCA/SVD + lstsq em lote,
   SW:5896/6007/6266) — lane GPU torch permanece.
8. Partes puras do `mesh_pyphi_iit` (TPM empírica, SCC, segmentos,
   controle nulo) — o `sia()` permanece pyphi upstream.
9. `compute_polyphonic_federation_coherence` (bridge:591) — pura,
   habilita coerência federada no Rust state_builder.
10. `_compute_entropy_1d/2d` (SW:3223/3231) — **corrigir antes** (§6.4).

Regras de porte (inalteradas, do plano fundido): shadow-first com
golden-master; paridade exige mapear fontes de ruído (Langevin, fallback
não-semeado, sutura RNN, piso 0.001); ABI pyo3 unificada (0.20 freud10d/nsh
vs 0.24 native, G12/F5); matemática de Φ/clamp vai para `kernel_compute`,
não para o native (D6); licença ND (G11) é decisão do Artífice.

---

## 6. Defeitos e riscos NOVOS encontrados nesta auditoria

### 6.1 Colisão de semântica "gaussian_phi_star" (3 formulações, 1 nome)

- **native** `omnimind-bayesian::compute_gaussian_phi_star` (lib.rs:307,
  lido 295–327): calcula `0.5·(Σ ln Σ_ii − ln|Σ|)` = **multi-informação
  / correlação total** — NÃO subtrai partição MIP alguma.
- **workspace** `compute_gaussian_phi_star` (SW:3413): proxy
  `MI_whole − média_i MI_parts` (sem MIP exaustiva, sem Schur) → tanh.
- **mesh** `compute_gaussian_phi_star` (mesh_continuous_phi:128): Φ*
  Oizumi **completo** com MIP por bisseção espectral + Schur.

Três grandezas diferentes com o mesmo nome; o inventário anterior marcou
o native como "A parcial" do Φ* — **impreciso**: o crate native não
computa Φ* (nenhuma partição), computa multi-informação. Risco: um
cutover que troque o proxy/mesh pelo crate native mudará o valor de Φ
silenciosamente. **Ação:** renomear no native para
`gaussian_multi_information` (ou implementar MIP) antes de qualquer
paridade; registrar as três fórmulas no SSOT de proveniência.

### 6.2 `PhiCalculator(states_matrix)` — tipo errado, Φ topológico vira sentinela

`shared_workspace.py:5179` chama `PhiCalculator(states_matrix)` com um
`np.ndarray`, mas a assinatura é
`PhiCalculator(complex: SimplicialComplex, ...)`
(topological_phi.py:175–183). O construtor não valida (só armazena);
a primeira chamada de `calculate_phi_with_unconscious()` dentro de
`partition_function` (SW:5185–5190) falha ao acessar a estrutura de
complexo e o `except` retorna **0.001 fixo**. Ou seja: a "função de
partição topológica real" restaurada em 2026-01-13 na prática devolve
a sentinela mínima para a `systemic_memory.affect_phi_calculation`
(SW:4179–4186). O Φ topológico do workspace está **morto por tipo**,
mascarado pelo fallback. (O `__main__` do pyphi_validator usa a API
correta — `SimplicialComplex` — o que confirma o contraste.)

### 6.3 `TranscendentKernel.phi_engine` instanciado e nunca usado

`omnimind_transcendent_kernel.py:139–140` cria `SimplicialComplex` +
`PhiCalculator`, e grep em todo o arquivo/repo mostra **nenhuma chamada**
a `self.phi_engine`. O Φ do kernel vem de
`OfficialPhiRealFormulation.calculate_phi_real` (TK:608), não da
topologia. Código morto que sugere uma capacidade (Φ topológico no
kernel) que não existe em runtime.

### 6.4 `_compute_entropy_1d` quebrada e sem callers

`shared_workspace.py:3223`: `def _compute_entropy_1d(data: np.ndarray)`
**sem `@staticmethod` e sem `self`** — se chamada como método, `data`
receberia `self`. Grep: zero callers. O inventário anterior marcou como
B ("pura"); na verdade está **inutilizável como está** — corrigir a
assinatura antes de portar (a irmã `_compute_entropy_2d`, 3231, tem o
decorator correto).

### 6.5 C++: MI fabricada + causal stub + teste de paridade incompleto

Já detalhado em §2.4/§2.5. Adicional: `setup.py` passa `-shared` em
`extra_compile_args` (redundante/incorreto para extension module — o
setuptools já linka como shared); inócuo hoje porque ninguém builda.

### 6.6 `pyphi_validator`: comentário/calibração falsos + dependência fantasma

§3.1: σ(−5)=0.0067 ≠ "0.1 prob_on" declarado; cross-validação
|ΔΦ|<0.2 entre grandezas distintas; pyphi ausente de requirements e do
ambiente. Se alguém "religar" o validador como ground-truth, obterá
 ImportError ou falsa convergência.

### 6.7 Agendamento dos lanes mesh não rastreável no snapshot

§4.2: artefatos frescos sem cron/systemd correspondente no repo. Para
auditoria de proveniência (quem gerou, quando, com que grafo), o
`mesh_pyphi_iit` já carimba `source_generation`=sha256 do grafo — bom —
mas o **gatilho** de execução está fora do versionamento. Registrar o
orquestrador externo no repo (ou systemd timer) é pendência de
governança, não de código.

### 6.8 Dois SharedWorkspace no mesmo daemon

§4.1: kernel e loop podem manter instâncias separadas (TK:136 cria a
sua; daemon:1925 cria outra se necessário; IL:1628 idem). O estado
"compartilhado" entre eles só se encontra via OMNIHOT1/disco. Não é bug
novo (já era conhecido como arquitetura de sutura), mas a leitura
integral confirma que **não há garantia de instância única** — qualquer
porte nativo do state-store precisa decidir explicitamente single-owner
(D1) antes de assumir que "o workspace" é um só.

---

## 7. Veredito

1. **C++ `cxx_workspace` é um protótipo órfão** (175+48+47+36 linhas de
   núcleo): nunca importado, não buildado no snapshot, ~5% da superfície
   do Python, MI fabricada (`0.8·corr`), R²=0 e causal=stub. **Não
   portar; aposentar.** O caminho nativo do workspace já existe e é
   melhor: escritor Python single-owner + leitor OMNIHOT1 Rust +
   matemática em `omnimind-bayesian`.
2. **`pyphi_validator.py` está morto** (zero importadores, pyphi não
   declarado/instalado). O lane PyPhi canônico vivo é
   `mesh_pyphi_iit.py` → `mesh_pyphi_latest.json` → bridge → daemon,
   com ausência honesta (estado atual: `skipped/no_recurrent_scc`,
   ibits=null). Partes puras (TPM empírica, SCC, segmentos, controle
   nulo) são candidatas B; `sia()` permanece upstream Python.
3. **`metric_provenance.py` é o SSOT** (51 métricas, 19 phi.*, 19
   aliases) — dado, não matemática; permanece Python, com manifesto
   exportável para consumo Rust. **`dodecatiad_metric_bridge.py`** é o
   árbitro read-side (seleção ontológica, coerência polifônica em duas
   bandas, dosagem D12/D13 em canais separados, fusão material de σ,
   PyPhi honesto) — majoritariamente C; a função pura
   `compute_polyphonic_federation_coherence` é a candidata B de maior
   valor para o Rust state_builder.
4. **O mapa de alimentação está fechado** (§4): cadeia in-process
   daemon→kernel→loop→workspace→dodecatiad_live, lanes mesh em paralelo
   acoplados por arquivo/SQLite, bridge como nó de fusão, Rust
   state_builder como consumidor read-side. O Φ "geométrico" tem **três
   formulações distintas com o mesmo nome** (§6.1) — unificar/nomear
   antes de qualquer porte.
5. **Fila de porte atualizada** (§5.3): `realization_metrics` já foi
   portado desde a última auditoria (falta cutover); os maiores gaps
   numéricos continuam sendo Granger VAR(p) completo e o Φ* com MIP;
   quatro defeitos novos (§6.2–6.5) devem ser corrigidos antes de
   qualquer paridade que envolva Φ topológico ou entropia.
6. **Nada foi executado nem alterado** — auditoria estática (a única
   execução foi `import pyphi` para verificar disponibilidade, que
   falhou, e contagens/parse de registry). Próximo passo sugerido:
   corrigir §6.2/§6.4 no Python (barato, desmascara sentinela), renomear
   a multi-informação no native (§6.1), e abrir shadow de
   `compute_polyphonic_federation_coherence` + Φ* MIP em Rust.

*Hermes (Nous Research) — 2026-11-19. Assinatura de superfície: leitura
integral do escopo pedido (9958 linhas) + 1650 linhas de janelas
auxiliares = 11 608 linhas, contabilidade verificada por `wc -l` e
soma em Python; nenhuma alteração em código de produção.*
