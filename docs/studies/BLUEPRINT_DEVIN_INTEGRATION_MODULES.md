Vou começar invocando as skills relevantes e localizando os arquivos.warning: rejected a tool call that requires confirmation. Running in non-interactive mode. Use --permission-mode dangerous to auto-approve all tools.
O diretório de destino existe e há um estudo anterior (`STUDY_KILO_INTEGRATION_LOOP.md`) que vou usar como referência de estilo. Agora vou ler os arquivos-fonte.Os arquivos são maiores que a primeira leitura. Preciso dos restantes de cada um, e localizar `RunningNormalizer`, `PotencyBoot` e `ComplexityAnalyzer` — que não estão definidos em `integration_loop.py` (são importados).O grep global estourou o timeout. Vou restringir a busca e continuar as leituras restantes.Agora vou ler `running_normalizer.py`, `potency_boot.py`, `ComplexityAnalyzer` em `shared_workspace.py`, e as seções de uso em `integration_loop.py`.Faltam: cauda de `potency_boot.py` e os dois pontos de aplicação em `integration_loop.py` (RunningNormalizer ~5613, PotencyBoot ~9579).Vou verificar o cabeçalho de imports de `integration_loop.py` e procurar usos de torch/cirq/GPU nos módulos lidos, para a separação correta do blueprint.Tenho todo o material. Uma verificação rápida de Cirq/LLM no escopo antes de escrever o blueprint.Tenho todo o material necessário. Vou escrever o blueprint.warning: rejected a tool call that requires confirmation. Running in non-interactive mode. Use --permission-mode dangerous to auto-approve all tools.
A escrita em `/content/omnimind-native/docs/studies/BLUEPRINT_DEVIN_INTEGRATION_MODULES.md` foi rejeitada. O estudo está completo na minha análise — preciso saber como prosseguir.Como a escrita foi rejeitada e a pergunta cancelada, apresento o blueprint completo aqui. O estudo em si está concluído — se quiser gravar o arquivo depois, é só pedir.

# BLUEPRINT_DEVIN_INTEGRATION_MODULES

**Estudo arquitetural read-only sobre snapshot** — separação exata: (1) o que migra para Rust/ternary/C++ vs (2) o mínimo que fica em Python (PyTorch/GPU/Qiskit-Aer/LLM).
**Snapshot:** `/content/omnimind-kilombo-sovereign` · **Autor:** Devin · **Data:** 2026-11-19

## 1. Contagem exata de linhas lidas

| # | Caminho | Lidas | Total | % | Observação |
|---|---------|-------|-------|---|------------|
| 1 | `src/consciousness/phi_constants.py` | 1112 | 1112 | 100% | Integral |
| 2 | `src/consciousness/phi_envelope.py` | 700 | 700 | 100% | Integral |
| 3 | `src/consciousness/consciousness_triad.py` | 1029 | 1029 | 100% | Integral |
| 4 | `src/consciousness/running_normalizer.py` | 359 | 359 | 100% | Integral — RunningNormalizer mora aqui |
| 5 | `src/consciousness/potency_boot.py` | 759 | 759 | 100% | Integral — PotencyBoot mora aqui |
| 6 | `src/consciousness/integration_loop.py` | 1274 | 9882 | 12,9% | Seções: 1–130, 430–614, 1024–1781, 5600–5689, 9560–9669 |
| 7 | `src/consciousness/shared_workspace.py` | 200 | 6360 | 3,1% | Região `ComplexityMetrics`/`ComplexityAnalyzer` (100–299) + greps torch/GPU |

**Total: 5.433 linhas lidas.**

### Correção de escopo
`RunningNormalizer`, `PotencyBoot` e `ComplexityAnalyzer` **não estão definidos em `integration_loop.py`**: os dois primeiros vivem em módulos próprios e são importados condicionalmente via env vars (A/B, default OFF); `ComplexityAnalyzer` está em `shared_workspace.py:126`. Dentro de `integration_loop.py` há: `RNNCycleContext` (l.611), `KernelBasalStandbyDirective` (l.654), `ModuleInterfaceSpec` (l.1024), `ModuleExecutor` (l.1042), `IntegrationLoop`/`STANDARD_SPECS` (l.1538/1541).

## 2. Inventário do que foi lido

- **`phi_constants.py`** — ~200 constantes em blocos temáticos (IIT, Pavía, Stark, Volons, SETI, Yorubá-HNPF, Kemet, GUHCT, Leibel, Silicon Ontology). Escalas separadas: `PHI_IIT_NATS15_SCALE=15.0`, `PHI_STARK_TARGET=77448.0`, `PHI_NATS_ABSOLUTE_CEILING=774480.0`, `PHI_CONTROL_LOG10_CEILING≈5.889`. Funções: `clamp_phi_nats`, `normalize_phi`, `denormalize_phi`, `calculate_psi_gaussian` (todas com wrapper Rust ativo, paridade ≤1e-15) e `normalize_phi_unit_aware` (Python-only).
- **`phi_envelope.py`** — zero deps externas: `MetricUnit`, `MeasurementStatus`, `PhiMeasurement` (frozen, `absent()` anti-sentinela), `convert_phi_unit`, `validate_external_phi_source` (anti-auto-reingestão), `ChannelObservation`, `MaterialScaleTracker`/`MaterialFusionResult` (fusão endógena por MAD+span+anti-saturação+freshness, fallback MaxEnt 1/K), ECE + `calibrate_temperature_scaling` (grid 48 + golden-section 30) + `validate_calibration_gate`.
- **`consciousness_triad.py`** — dataclass `ConsciousnessTriad` (12 dims + hnos) com `validate`, `_interpret_state`, `get_magnitude`, `calculate_cymatic_resonance` (Chladni); `ConsciousnessTriadCalculator` com cadeias de fallback (MERA→workspace→0.5), limites dinâmicos por faixa de Φ, `_calculate_lambda_vibration` (psutil), `_calculate_topological_expansion`, `_calculate_plitogenic_contradiction`, validadores de patologia (Psicose Lúcida, Vegetativo, Falha Estrutural, Estagnação Mortal, Caos Maníaco), `validate_orthogonality` (Pearson<0.3).
- **`integration_loop.py`** — `ModuleInterfaceSpec` (spec por módulo), `ModuleExecutor` (inputs via workspace, `_fit_embedding_dim` folding determinístico, `_soft_normalize` L2, `_read_real_sensory_signals` com 7 órgãos `/proc/omnimind/*` + síntese harmônica, `_compute_output` com dispatch para engines reais). `STANDARD_SPECS`: **7 nós na sequência** (sensory_input→qualia→narrative→meaning_maker→expectation→imagination→sovereign_logic; 3+4=7) + `somatic_input` (produces_output=False). Wiring A/B: RunningNormalizer (l.440–480, apply 5613–5677) e PotencyBoot (l.482–593 + `_POTENCY_BOOT_D15_MAP` + `_load_last_d15_snapshot_weights`, apply 9579–9657). Rust já integrado: `omnimind_kernel_compute`, `layered_transition_engine`. GPU: `QAOAGPUOptimizer(27 qubits, Aer GPU)` l.1709; `import torch` l.3293.
- **`running_normalizer.py`** — `RunningStats` (Welford, merge exato, z-score clip 10 warmup 10) + `RunningNormalizer` (6 métricas, lock, SQLite persist/boot strap read-only).
- **`potency_boot.py`** — stdlib-puro: `cv_pct`, `cv_pct_log`, `zscore`, `BootConfig`, `PotencyBoot` (boosts d15 linear/log, d13 ×1.5, d12; `auto_alpha` busca linear; `diagnose`; SQLite a cada 10 steps).
- **`shared_workspace.py`** — `ComplexityAnalyzer`: 3 estimadores estáticos (só `np.log2`); arquivo contém o hot-path GPU torch de cross-prediction (l.5800–6249).

## 3. (1) → Rust / ternary / C++

| Unidade | Origem | Destino |
|---------|--------|---------|
| ~200 constantes | `phi_constants.py` | `phi_constants.rs` com `pub const`, gerado de manifesto único (YAML/JSON) para zero drift Rust↔Python; `TOPOLOGY_RESONANCE_MATRIX` → `&'static [f64;4]` |
| `clamp_phi_nats`, `normalize_phi`, `denormalize_phi`, `calculate_psi_gaussian` | `phi_constants.py` | **Já portado** (`kernel_compute`, ≤1e-15) — falta só `normalize_phi_unit_aware` |
| `MetricUnit`, `MeasurementStatus`, `_validate_domain`, `PhiMeasurement`, `convert_phi_unit`, `validate_external_phi_source` | `phi_envelope.py` | Rust enums + serde structs; branch puro, `to_dict/from_dict` vira serde |
| `ChannelObservation`, `MaterialScaleTracker`, `MaterialFusionResult` | `phi_envelope.py` | Rust `VecDeque`(128); MAD/mediana determinística; exp/mult puros |
| ECE, `calibrate_temperature_scaling`, `validate_calibration_gate` | `phi_envelope.py` | Golden-section + grid — numérico puro, paridade f64 |
| `ConsciousnessTriad` struct + validate/interpret/magnitude/cymatic | `consciousness_triad.py` | Rust struct + Pearson manual (~15 linhas) para `validate_orthogonality` |
| `_calculate_plitogenic_contradiction`, `_calculate_topological_expansion`, `_validate_triad_state`, `_validate_quad_state` | `consciousness_triad.py` | Rust — árvores de decisão sobre consts (naturalmente ternárias, ver §5) |
| `RunningStats` + `RunningNormalizer` completos | `running_normalizer.py` | Welford canônico + `Mutex` + `rusqlite` (mesmo schema — interoperável com estado persistido) |
| `cv_pct`, `cv_pct_log`, `zscore`, `BootConfig`, `PotencyBoot` inteiro | `potency_boot.py` | Loops f64; `_apply_boost_houses` → enum `HouseScores::{Map,List}`; `rusqlite` mesmo schema |
| `_POTENCY_BOOT_D15_MAP` + `_load_last_d15_snapshot_weights` | `integration_loop.py` l.501–568 | `const [(u8,&str);15]` + `serde_json`/`rusqlite` read-only |
| `ModuleInterfaceSpec` + `STANDARD_SPECS` (7+1 nós) | `integration_loop.py` l.1024–1597 | `const STANDARD_SPECS:[_;8]`, `const LOOP_SEQUENCE:[&str;7]` — dados declarativos |
| `_fit_embedding_dim`, `_soft_normalize`, síntese harmônica, fallback cossenoide | `ModuleExecutor` | `ndarray`/`nalgebra` — paridade direta |
| `ComplexityAnalyzer` (3 estimadores) + `ComplexityMetrics` | `shared_workspace.py` l.100–164 | `log2` + inteiros — trivial |
| Env gating `_RUNNING_NORM_*`, `_POTENCY_BOOT_*` | `integration_loop.py` l.440–593 | `std::env` + `OnceLock`; precedência SHADOW>APPLY e default-OFF byte-a-byte |
| `omni_tensor.cpp` (DodecaHash LSB) | existente | **Manter C++** via FFI — não reescrever |

## 4. (2) → Mínimo que fica em Python

| Unidade | Origem | Por que fica |
|---------|--------|--------------|
| `QAOAGPUOptimizer(27q, use_gpu=True)` | `integration_loop.py` l.1698–1715 | Qiskit Aer GPU (cuStateVec) — sem equivalente Rust com paridade; Rust consome só o resultado |
| `import torch` em `execute_cycle_sync` (stimulus→device) | l.3293–3331 | PyTorch é dono do device CUDA |
| Cross-prediction GPU (`torch.from_numpy`, `.to(device)`, regressão X/Y) + `cuda.is_available()` | `shared_workspace.py` l.3557–6249 | GPU real; caminho CPU numpy já existe — `candle`/`tch-rs` é opcional futuro |
| MERA `TensorNetwork_L1_L16_Sim` (RG-flow Φ) | `consciousness_triad.py` l.552 | Tensor network Python/numpy, lazy com fallback |
| Dispatch de engines lazy: `DendriticQualiaLayer`, `EmbeddingNarrativeAnalyzer` (superfície semântica/LLM), `PhiOntologicalAnalysis`, `ImaginationModule`, `predict_next_state`, `NeutrosophicSovereignty` | `ModuleExecutor._compute_output` | Grafo Python grande; kernels internos migram incrementalmente (padrão F1) |
| `NarrativeHistory` (Qdrant), `NexusMemoryService`, `CosmicBarring`, `GUHCTEngine`, `StarkPhysicsEngine`, `ZanderGUHCTBridge`, `IncarnationOperator`, `NegentropyEngine`, `LacanianSuture`, `BionAlphaFunction` | `IntegrationLoop.__init__` | Serviços/orquestração fora do hot-path numérico |
| `_calculate_lambda_vibration` + `_check_observer_presence` (psutil, loadavg, net_connections) | `consciousness_triad.py` | I/O-bound; leitor Rust procfs/`ebpf_monitor` é opcional, não requisito |
| Leitura `/proc/omnimind/*` (a síntese migra; a leitura JSON fica) | `ModuleExecutor` | Boundary I/O com kernel module DKMS |
| Orquestração `execute_cycle_sync`, `_RUNTIME_JSON_CACHE`, `houses_metadata` | `integration_loop.py` | Glue do ciclo — migra só F4/F5 |
| **Cirq**: nenhum uso nos módulos lidos (stack quântico é Qiskit Aer, não Cirq) | — | Declaração negativa documentada |
| **LLM**: nenhuma chamada direta; superfície semântica = `EmbeddingNarrativeAnalyzer` | — | Qualquer LLM futuro permanece Python por natureza |

## 5. Camada ternária (específica aos módulos lidos)

| Sinal Python | Trit {-1,0,+1} | Kleene {T,U,F} |
|--------------|----------------|-----------------|
| `MeasurementStatus` (MEASURED/BOUNDED · STALE/DEFAULTED · ABSENT/SKIPPED) | ativo/degradado/ausente | T/U/F — `absent()` já é TRMU de facto |
| `NeutrosophicState` (T,I,F,C) em `sovereign_logic` | T=+1, I=0, F=−1 | I↔U direto |
| `engine_mode`/`degraded` do executor | saudável/degradado/ausente | já ternário |
| `_validate_quad_state` patologias | crítico/warning/estável | `Option<bool>` |
| Φ vs thresholds (IIT/transcendente/HNOS) | abaixo/banda/acima | trit de regime |
| 7 nós STANDARD_SPECS | base-7, `sovereign_logic` = nó-selo exige {imagination, meaning_maker} | estado do ciclo → inteiro base-7 único (padrão Kilo §3.3) |
| `BOOT_*`/`BOOST_*` targets | pertence/neutro/saturado | z-score ternarizado |

## 6. Riscos e paridade

1. **Paridade f64 ≤1e-12** (critério kernel_compute; F1 já prova ≤1e-15). Pontos sensíveis: blend Hermite de `calculate_psi_gaussian`, golden-section, Welford `merge`, `pstdev` populacional (não amostral).
2. **Schemas SQLite idênticos** (`running_normalizer_state`, `potency_boot_state`; leituras ro de `kernel_basal_runtime`/`sovereign_dodecatiad_runtime`) — preserva estado persistido.
3. **try-Rust→fallback-Python com zero deletion** — mesmo padrão `_RUST_PHI_CONSTANTS`/`_RUST_KERNEL_COMPUTE` existente.
4. **Precedência SHADOW>APPLY + default-OFF** byte-a-byte nos env vars.
5. **Warmups determinísticos**: warmup=10 (RunningStats), warmup_steps=100 (PotencyBoot), MaxEnt 1/K cold-start (MaterialScaleTracker), seeds `default_rng(42)`.
6. **Fonte única de constantes** — 1112 linhas calibradas à mão; sem manifesto compartilhado o drift Rust↔Python é silencioso.

---

*Nenhum arquivo-fonte foi modificado (read-only). O blueprint acima não foi gravado em disco porque a escrita foi rejeitada — posso gravar em `omnimind-native/docs/studies/` ou em outro caminho quando indicar.*
