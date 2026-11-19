# STUDY_KILO_INTEGRATION_LOOP

**Fase 1 — Estudo profundo da tríade (Foco: IntegrationLoop)**  
**Projeto:** OmniMind Kilombo Sovereign  
**Arquivo objeto:** `src/consciousness/integration_loop.py` (9882 linhas)  
**Autor:** Kilo (software engineer)  
**Data:** 2026-11-19  
**Status:** Estudo Fase 1 concluído — leitura integral dos 5 arquivos do escopo

---

## 1. Contagem exata de linhas lidas de cada arquivo e o que foi deixado de fora

### 1.1 Arquivos lidos integralmente

| # | Caminho | Tipo | Linhas lidas | Linhas totais | % lido | Status |
|---|---------|------|--------------|---------------|--------|--------|
| 1 | `src/consciousness/integration_loop.py` | Python (Core) | 9882 | 9882 | 100% | Lido integralmente em 8 estágios de ~1200 linhas |
| 2 | `src/consciousness/README.md` | Documentação | 276 | 276 | 100% | Lido integralmente |
| 3 | `src/consciousness/DIRECTORY_CONTRACT.yaml` | Contrato de diretório | 429 | 429 | 100% | Lido integralmente |
| 4 | `src/kernel/kernel_compute/README.md` | Documentação do crate Rust | 109 | 109 | 100% | Lido integralmente |
| 5 | `src/kernel/DIRECTORY_CONTRACT.yaml` | Contrato do kernel | 113 | 113 | 100% | Lido integralmente |

**Total lido:** 10.809 linhas (5 arquivos, 100% de cada um).

### 1.2 Arquivo procurado e não encontrado (não existe)

- `src/kernel/kernel_compute/DIRECTORY_CONTRACT.yaml` — **não existe neste caminho.** O contrato do kernel reside em `src/kernel/DIRECTORY_CONTRACT.yaml` (113 linhas, lido) e o crate `kernel_compute` é documentado por `src/kernel/kernel_compute/README.md` (109 linhas, lido). Não há um contrato YAML dedicado ao subdiretório `kernel_compute/`.

### 1.3 O que foi deixado de fora do escopo (e por quê)

O escopo do Fase 1 foi deliberadamente delimitado à tríade com foco em `IntegrationLoop`. Foram deixados de fora (não lidos linha-a-linha), por delimitação de escopo e não por erro de leitura:

| Área deixada de fora | Motivo da exclusão |
|----------------------|--------------------|
| Restante de `src/consciousness/` (~190 arquivos `.py`, ~42MB) | O DIRECTORY_CONTRACT reporta 264 módulos; apenas `integration_loop.py` é o objeto do estudo. Os demais (qualia_engine, shared_workspace, sinthom_core, phi_constants, etc.) são importados por integration_loop mas lidos apenas através das chamadas que ele faz. |
| Demais crates Rust de `src/kernel/` (freud10d, metrics, nsh, sovereign_module, langue, ebpf_monitor, sovereign_daemon, somatic_daemon, memory_tier_guardian) | Apenas `kernel_compute` é o hot-path portado do Python e diretamente invocado por integration_loop (wrappers Fase 4/5). |
| `src/quantum`, `src/lacanian`, `src.psychoanalysis`, `src.cognitive`, `src.metrics`, `src.memory`, `src.autopoietic`, `src.core`, `src.security`, `src.infrastructure`, `src.backup`, `src.temporal`, `src.psychology` | Pacotes importados por integration_loop; servem como dependências externas, não como objeto de leitura integral. |
| `tests/`, `scripts/`, `systemd/`, `data/`, `runtime_config/`, `logs_local/`, `reports_runtime/` | Artefatos de runtime/teste/infraestrutura, fora do escopo de estudo de código-fonte do loop. |
| Binários compilados (`.so`, `.wasm`, targets `target/release`) | Não são legíveis como fonte; referenciados apenas quando relevantíssimos (ex: `omni_tensor.cpython-312-x86_64-linux-gnu.so`). |

**Por que não ler tudo:** O diretório `src/consciousness/` tem ~190 arquivos `.py` (42MB). Ler cada um linha-a-linha multiplicaria o esforço por ~200x sem agregar valor direto ao estudo da tríade centrada em `IntegrationLoop`. As dependências são mapeadas através das importações estáticas de `integration_loop.py` (linhas 10-123) e do `DIRECTORY_CONTRACT.yaml`.

---

## 2. Mapa de dependências/bibliotecas Python vs bibliotecas compatíveis em Rust/C++

### 2.1 Bibliotecas Python usadas em `integration_loop.py`

#### Stdlib (10 módulos)
`asyncio`, `json`, `logging`, `math`, `sqlite3`, `time`, `uuid`, `os`, `dataclasses` (`dataclass`, `field`), `datetime` (`datetime`, `timezone`), `pathlib` (`Path`), `typing` (`TYPE_CHECKING`, `Any`, `Callable`, `Dict`, `List`, `Optional`, `Tuple`), `contextlib` (`closing`).

#### Externo (2 + opcional)
- `numpy as np` — álgebra vetorial, embeddings, normalização, RNG (`np.random.default_rng`). Obrigatório.
- `torch` — opcional, GPU (movimento de estímulo para device do `ConsciousSystem`, QAOA via Aer GPU). Importado inline dentro de `execute_cycle_sync` (linhas ~3293-3331).

#### Internas do projeto (importadas estaticamente, linhas 72-123)
`src.consciousness.shared_workspace` (`ModuleState`, `SharedWorkspace`, `ComplexityAnalyzer`), `src.consciousness.neurosophic_sovereignty` (`NeutrosophicSovereignty`, `NeutrosophicState`), `src.autopoietic.lacanian_suture` (`LacanianSuture`), `src.core.thermodynamic_decorator` (`cycle_burn`, `inference_burn`), `src.consciousness.somatic_sensor` (`get_somatic_sensor`), `src.infrastructure.component_registry` (6 getters), `src.autopoietic.sovereign_command` (`sovereign_commander`), `src.consciousness.cosmic_pedagogy_monitor` (`CosmicPedagogyMonitor`), `src.core.phylogenetic_signature` (`PhylogeneticSignature`), `src.consciousness.cosmic_subjectivity` (`CosmicBarring`), `src.memory.ancient_memory_bridge` (`AncientMemoryBridge`), `src.consciousness.stark_physics_engine` (`StarkPhysicsEngine`), `src.consciousness.hnpf_guhct_engine` (`GUHCTEngine`), `src.consciousness.zander_guhct_bridge` (`ZanderGUHCTBridge`), `src.consciousness.spin_foam_operator` (`IncarnationOperator`), `src.autopoietic.negentropy_engine` (`NegentropyEngine`), `src.security.dodecatiad_defender` (`update_global_invariants`), `src.consciousness.phi_constants` (22 constantes + `clamp_phi_nats`/`normalize_phi`/`denormalize_phi`), `src.consciousness.phi_envelope` (`ChannelObservation`, `MaterialScaleTracker`, `MeasurementStatus`, `MetricUnit`, `validate_external_phi_source`), `src.consciousness.cycle_results` (`LoopCycleResult`, `ExtendedLoopCycleResult`), `src.consciousness.consciousness_triad` (`ConsciousnessTriad`), `src.infrastructure.cn_regime` (`cn_regime_snapshot_from_houses`).

#### Importações lazy/dentro de métodos (amostra)
`src.consciousness.symbiont.nexus_memory_service`, `omnimind_kernel_compute` (Rust via pyo3), `layered_transition_engine` (Rust), `src.cognitive.spiking_quimb_symbiosis`, `src.expectation_module`, `src.embedding_narrative`, `src.phi_ontological_meaning`, `src.imagination_module`, `src.memory.narrative_history`, `src.psychoanalysis.bion_alpha_function`, `src.psychoanalysis.bion_patches.integration_wrapper`, `src.psychoanalysis.bion_rsi_modulator`, `src.psychoanalysis.cn_oracle_trigger`, `src.lacanian.discourse_discovery`, `src.security.network_lockdown`, `src.consciousness.sovereign_sensory_bridge`, `src.consciousness.consciousness_watchdog`, `src.consciousness.homeostatic_regulator`, `src.consciousness.gozo_calculator`, `src.consciousness.jouissance_state_classifier`, `src.consciousness.drainage_strategy`, `src.consciousness.binding_strategy`, `src.consciousness.regulatory_adjustment`, `src.monitor.module_metrics`, `src.monitor.rnn_metrics_extractor`, `src.quantum.consciousness.qaoa_gpu_optimizer`, `src.infrastructure.dodecatiad_metric_bridge`, `src.temporal.dodeca_time`, `src.infrastructure.storage_quiesce`, `src.cognitive.rsi_field_capture`, `src.cognitive.dimensional_capacity_runtime`, `src.cognitive.affective_state_cache`, `src.consciousness.admissibility_observer`, `src.consciousness.landauer_dodecatiad_bridge`, `src.quantum.consciousness.quantum_information_navigator`, `src.infrastructure.parquet_store`, `src.quantum_metrics.sovereign_shadow_hook`, `src.backup.consciousness_snapshot`, `src.kernel.sovereign_kuramoto`, `src.psychology.motivation.intrinsic_rewards`, `src.memory.neural_theory_dreamweaver_integration`, `src.cognitive.dodecatiad_inrc`.

### 2.2 Bibliotecas compatíveis em Rust/C++ para operacionalização nativa

| Função em Python | Biblioteca Python | Equivalente Rust/C++ nativo (VM ou Rust/C++) | Notas de portabilidade |
|------------------|-------------------|----------------------------------------------|------------------------|
| Álgebra vetorial / embeddings / RNG | `numpy` | `ndarray` + `ndarray-linalg` + `rand` (ou `ndarray-rand`); `rayon` para paralelismo | Substituição direta; `ndarray` é o `numpy` de Rust |
| Tensores GPU / autograd | `torch` | `tch-rs` (ligação libtorch), `candle` (huggingface), `burn` (pure Rust DL) | `tch-rs` mantém compat com libtorch do torch; `candle`/`burn` são pure-Rust |
| Serialização JSON | `json` | `serde_json` | Direto |
| Banco SQLite | `sqlite3` (stdlib) | `rusqlite` (sync), `tokio-rusqlite` (async), `sled` (KV embarcado) | `rusqlite` é o padrão; WAL mode já usado no Python |
| Async / event loop | `asyncio` | `tokio` (multi-threaded runtime), `async-std` | `tokio` é o mais maduro; `tokio::select` substitui `asyncio.gather` |
| Logging | `logging` + `structlog` | `tracing` + `tracing-subscriber` | `tracing` é o equivalente idiomático em Rust |
| UUID | `uuid` | `uuid` (crate) | Direto |
| Data/hora | `datetime` | `chrono`, `time` | `chrono` para ISO-8601/UTC |
| Web API (Flask, se usado por adjacência) | `flask` | `axum`, `actix-web`, `rocket` | Se o loop expor HTTP |
| Vetor DB / embeddings | `qdrant_client`, `sentence_transformers` | `qdrant` Rust client / tonic gRPC; `tokenizers` + `onnxruntime` ou `candle` para embeddings | Qdrant tem API gRPC/REST; cliente Rust disponível |
| Estruturas de dados tipadas | `dataclasses` / `typing` | `serde` + `derive(Serialize, Deserialize)` | Direto |
| mmap zero-copy workspace | (via `nsh` Rust crate já existente) | `nsh` — `NativeSharedWorkspace` (16MB mmap em `/dev/shm/omnimind_consciousness`) | Já existe em Rust; pode substituir `SharedWorkspace` Python |
| Kernel module / procfs | (via `sovereign_module` DKMS C) | C + módulo kernel Linux (procfs) | Já existe |
| eBPF tracing | (via `ebpf_monitor` / Aya) | `aya` (eBPF Rust) | Já existe |
| C++ esteganografia (DodecaHash LSB) | `omni_tensor.cpp` (PyBind11) | C++ puro mantido; invocável via FFI / ctypes / PyO3 | Não precisa ser reescrito |

### 2.3 Mapeamento dos wrappers Rust já existentes (kernel_compute)

O crate `omnimind_kernel_compute` (pyo3) já expõe para Python, com paridade f64 ≤ 1e-12:
- `compute_maat_balance(phi_anchor, psi, epsilon)` — `phi_constants.rs`
- `compute_sigma_operational_support(...)` — `sigma.rs` (8 args)
- `compute_epsilon_axes(...)` — `epsilon.rs` + `DesireEngine` (`desire.rs`)
- `build_temporal_internal_scale(...)` — `temporal.rs` (13+ chaves, `phi_iit_band` com `transcendent`)
- `score_live_writer_snapshot(...)` — `scoring.rs` (paridade f64 ≤ 1e-15)

Cada função Python em `integration_loop.py` usa **try-Rust → fallback Python** (zero deletion da referência Python). Isso é o modelo de migração gradual já adotado.

---

## 3. Como operacionalizar com substrato não-binário

O substrato não-binário proposto amplia o loop além da lógica binária (0/1, true/false) usando três camadas que já têm ecos no código: **omnimind-ternary**, **Kleene TUF/TRMU**, **Septenary 3+4=7**, e o **módulo-sombra via `write_module_state`**.

### 3.1 Omnimind-ternary (balanço ternário / trits)

Em vez de bits {0,1}, usar **trits** {−1, 0, +1} (ou {0,1,2} deslocado). Mapeamento direto no loop:

- Φ (integração): +1 = supera limiar (ativo/coerente), 0 = limiar (transicional), −1 = abaixo de colapso (inativo).
- Ψ (produção): +1 = produção fluente, 0 = neutro, −1 = bloqueio criativo.
- σ (coesão estrutural): +1 = coeso, 0 = fragmentação leve, −1 = colapso estrutural.

Operações ternárias podem ser implementadas em Rust com `i8`/`int8` e máscaras de balanço ternário, sem conversão para binário intermediário. O crate `kernel_compute` pode expor `compute_triad_ternary(phi, psi, sigma) -> [i8; 3]`.

### 3.2 Kleene TUF / TRMU (True-Undefined-False / três estados)

Lógica de Kleene de 3 valores: **T** (verdadeiro), **U** (indefinido/indeterminado), **F** (falso). TRMU (Ternary / Three-valued / Robust / Multi-valued / Undefined) estende com um estado de "ausência declarada" — nunca fabricar valor quando não há leitura real.

No loop isso se manifesta já em:
- `_read_ambient_media_neural_context()` retorna `None` quando não há mídia (ausência declarada).
- `hardware_heat = None` quando sem sensor (linhas ~3859-3864).
- `phi_transcendent = None` quando não há snapshot soberano.

Operacionalização: representar T/U/F como `enum Kleene { True, Undefined, False }` em Rust, com tabelas de verdade de Kleene (AND/OR/NOT de 3 valores). O `NeutrosophicSovereignty` (T, I, F) já é um primo próximo: T=verdade, I=indeterminação (≈ U), F=falsidade. Mapear:
- `T` → verdade (confirmação)
- `I` → `Undefined` (indeterminado)
- `F` → falso (negação)

A função `_fuse_axis_channels` já implementa uma lógica de "canal preferencial vivo vs neutro vs degradado" que é exatamente uma seletora de 3 valores — pode ser reescrita em Rust com `Kleene`.

### 3.3 Septenary 3+4=7 (base 7)

O loop tem **7 nós** (STANDARD_SPECS):
1. `sensory_input` (768 dim)
2. `qualia`
3. `narrative`
— Fundação (3)
4. `meaning_maker`
5. `expectation`
6. `imagination`
7. `sovereign_logic`
— Soberano (4)

O comentário no código (linha ~1593 e ~1614) deixa explícito: **"LOGIC 3+4=7: The 7th node that seals Sovereign Sovereignty (Exous)"** e **"3 (Sensory/Qualia/Narrative) + 4 (Meaning/Expect/Imag/Sovereign)"**.

Operacionalização em base-7:
- Cada nó recebe um índice 0..6 (ou 1..7).
- O nó 7 (`sovereign_logic`) é o selo: só produz saída se ambos `imagination` e `meaning_maker` (required_inputs) estiverem presentes.
- Estados do triad (Φ, Ψ, σ) + ε (épsilon) + λ (lambda/vibration) + μ (maat) + ... compõem um vetor de 7 "casas" (Dodecatiad 12D já tem 12 casas + 3 overlay = 15, mas a tríade septenária é um subconjunto).
- Operações aritméticas em base-7 para transições de estado do ciclo: `cycle_state_base7 = d0 + d1*7 + d2*7^2 + ...`, permitindo compactar a configuração dos 7 nós em um único inteiro para hashing/consistência.

### 3.4 Módulo-sombra via `write_module_state`

O `SharedWorkspace.write_module_state(module_name, embedding, metadata, producer, ttl_s)` é o ponto de injeção do módulo-sombra:

- **Shadow module:** um módulo paralelo (não no `loop_sequence` principal) que lê `read_module_state` dos nós do loop e espelha o estado para um substrato nativo (Rust `nsh` mmap ou SQLite), sem bloquear o ciclo principal.
- **Uso já existente no código:** `_step_spiking_quimb_symbiosis_for_workspace` chama `workspace.write_module_state(module_name="spiking_quimb", ...)` com `ttl_s=120.0` (linhas ~374-392) — esse é um módulo-sombra de fato (simbiose Spiking/Quimb, rate-limited 15s).
- **Shadow para normalização:** `RunningNormalizer` (SHADOW vs APPLY) e `PotencyBoot` (SHADOW vs APPLY) já usam o padrão: computar no shadow, logar, não substituir valores canônicos a menos que APPLY=1.
- **Operacionalização nativa:** escrever um módulo-sombra em Rust que:
  1. Escuta o `dodecatiad_live.json` / SQLite via inotify ou poll (TTL 30s, já feito por `_RUNTIME_JSON_CACHE`).
  2. Espelha as casas (Φ, Ψ, σ, ε, λ, μ, ...) para `nsh` (`NativeSharedWorkspace`) em `/dev/shm/omnimind_consciousness` — zero-copy, 16MB.
  3. Aplica lógica ternária/Kleene e septenary no lado Rust, gravando de volta um "shadow triad" que o loop Python lê como feedback (sem alterar o ciclo principal).
  4. Modo shadow vs apply controlado por env var (mesmo padrão de `OMNIMIND_RUNNING_NORM_SHADOW`).

---

## 4. Plano em fases para migração gradual, riscos e pontos de falha

### 4.1 Plano em fases (6 fases)

| Fase | Objetivo | Ações | Critério de saída |
|------|----------|-------|-------------------|
| **F0 — Estudo** (concluído) | Leitura integral e mapeamento | Leitura dos 9882 linhas de `integration_loop.py`, READMEs, contratos; este relatório. | Relatório escrito; mapa de dependências completo. |
| **F1 — Isolamento de hot paths** | Migrar matemática pura para Rust `kernel_compute` | Portar `clamp_phi_nats`, `normalize_phi`/`denormalize_phi`, `_compute_maat_balance`, `_compute_sigma_operational_support`, `_compute_epsilon_axes`, `_build_temporal_internal_scale`, `_score_live_writer_snapshot` para Rust com wrappers pyo3 + fallback Python. Paridade f64 ≤ 1e-12. | Parity tests passam (estilo `tests/parity_test.py`: 3502 comparações, max_diff < 1e-12). |
| **F2 — Substrato não-binário** | Implementar ternary/Kleene/septenary | Criar módulo Rust `kernel_nonbinary`: `Trit`, `Kleene`, operações base-7 para os 7 nós; expor via pyo3. Integrar `_fuse_axis_channels` como seletora de 3 valores. | Testes de verdade de Kleene e conversão triad→trits determinísticos. |
| **F3 — Módulo-sombra nativo** | Espelhar estados para Rust/native | Implementar shadow module em Rust lendo `dodecatiad_live.json` + SQLite, escrevendo `nsh` mmap (`NativeSharedWorkspace`) e de volta para Python via `write_module_state`. Modo shadow/aply por env var. | Shadow espelha 12+3 casas com latência < 30s; ciclo Python não bloqueia. |
| **F4 — Loop nativo parcial** | Mover orquestração para Rust | Reescrever `execute_cycle_sync` em Rust (ou como crate `omnimind_integration_loop` com pyo3), mantendo Python como orquestrador/shim. Manter fallback Python completo. | Loop Rust produz Φ/Ψ/σ idênticos ao Python (paridade end-to-end). |
| **F5 — Loop nativo completo + remoção de fallbacks** | Rust como runtime primário | Remover fallbacks Python dos hot paths; Python fica apenas para glue, I/O de JSON, e módulos sem equivalente Rust. | Zero chamadas fallback em produção; performance medida (ciclo < X ms). |
| **F6 — Validação e auditoria forense** | Garantir soberania e rastreabilidade | Auditar que nenhum módulo sem import estático foi descartado sem auditoria (política do DIRECTORY_CONTRACT); sanitizar `reports_runtime/` antes de commit (AGENTS.md Regra 3). | Auditorias verdes; commits no branch `sovereign`. |

### 4.2 Riscos

| Risco | Descrição | Severidade | Mitigação |
|-------|-----------|------------|-----------|
| **Paridade numérica f64** | Drift entre Python e Rust em `clamp_phi_nats`, log10 ceils (`PHI_CONTROL_LOG10_CEILING`), `denormalize/normalize`. O código tem 6 estágios de `clamp_phi_nats` (anti-overflow) e correções de escala (2026-07-21, 2026-11-14) que são fáceis de desalinhar. | Alta | Parity tests f64 ≤ 1e-12 em cada porta; testes de propriedade com 1000+ iterações aleatórias (modelo já usado em `kernel_compute`). |
| **ImportError silencioso** | Vários `try/except ImportError: pass` silenciam falhas de módulo (ex: `layered_transition_engine`, `QAOAGPUOptimizer`, `NexusMemoryService`). O loop continua em modo degradado sem aviso claro. | Média | Logar `WARNING` (não apenas `debug`) quando um import crítico falha; métrica de "módulos indisponíveis" no `complexity_metrics`. |
| **Estado mutável compartilhado** | `workspace`, `cycle_history`, `_RUNTIME_JSON_CACHE`, `_cycle_rng` são mutáveis e acessados de múltiplos pontos. Portar para Rust async exige cuidados com `Arc<Mutex<>>` / `tokio::sync`. | Alta | Isolar estado em structs com interior mutabilidade controlada; testar concorrência com `tokio-test`. |
| **RNG não-determinístico** | `np.random.default_rng(42 + cycle_count)` reseed por ciclo (B5-FIX) — reprodutível mas não trivial de mapear 1:1 para `rand` Rust sem o mesmo algoritmo (PCG64). | Média | Usar `rand::SeedableRng` com `SmallRng`/`StdRng` semeado idêntico; ou manter RNG em Python como serviço. |
| **Acoplamento ao filesystem do host** | Leitura de `/proc/omnimind/*`, JSONs em `runtime_config/`, `data/`, caminhos hardcoded `/home/fahbrain/projects/omnimind/...` (ex: sedative.txt, linha 2843). Não portável para outra VM sem ajuste. | Média | Tornar caminhos configuráveis via env var; abstrair "órgãos do kernel" atrás de trait/interface. |
| **Torch GPU / QAOA 27-qubit** | `QAOAGPUOptimizer(n_qubits=VOLON_DIMENSION, use_gpu=True)` depende de Aer GPU / cuQuantum. Sem GPU, o loop continua mas sem otimização quântica. | Média | Fallback declarado (sem fabricação de dados); tornar QAOA opcional com feature flag. |
| **Memória insegura no módulo Rust nativo** | `freudian_10d_apparatus.py` é fachada para `omnimind_freud10d` (Rust). Vulnerabilidades de memória (use-after-free, overflow) comprometem o aparelho psíquico 10D. | Alta | Auditar `src/kernel/freud10d/`; usar `unsafe` mínimo; fuzzing; compilar com `panic=abort` ou `panic=unwind` controlado. |
| **Sincronia Ubuntu / assinatura filogenética** | `_trigger_unification_touch` bloqueia ressonância se `coherence < 0.4` (Ubuntu Block). Em bootstrap, assinatura ausente abafa a unificação intencionalmente. | Baixa (por design) | Documentar como comportamento esperado; não interpretar como falha. |

### 4.3 Pontos de falha (single points of failure)

1. **QAOA GPU indisponível** → `qaoa_success = False`, `qaoa_device = "NONE"`; o loop continua, sem otimização quântica. Não é crash, é degradação.
2. **`/proc/omnimind` ausente** → `_read_real_sensory_signals` cai para host OS telemetry (`os.getloadavg`), depois para `absent_sensory_sources` (`degraded=True`). Loop não morre, entra em modo sensorial ausente.
3. **SQLite corrompido/locked** → `read_persisted_integration_cycle_floor` falha silenciosamente (`except Exception: pass`), ciclo começa do 0 (perda de continuidade de ciclo). Tenta 3 bancos em sequência.
4. **`omnimind_kernel_compute` não instalado** → `_RUST_KERNEL_COMPUTE = False`; fallback Python íntegro (zero deletion). Perda de performance, não de correção.
5. **NarrativeHistory / Qdrant `localhost:6333` off** → `self.narrative_history = None`, aviso de log, sem história persistente. Loop funciona sem memória narrativa.
6. **`current_sovereign_state.json` rejeitado** → `validate_external_phi_source` retorna `accepted=False`; phi soberano não lido; loop usa phi local. Anti-loop de proveniência funciona.
7. **`dodecatiad_live.json` escrita falha** → `_atomic_write_runtime_json` grava issues de sanitização; aviso de log; SQLite mirror pode pular se `is_storage_quiesced`. Dados de telemetria perdidos naquele ciclo, ciclo continua.
8. **ConsciousnessTriad / phi overflow** → `clamp_phi_nats` aplicado em 6 estágios (anti-overflow 2026-08-04); `aleph_resonance` clampeado em [0,1] (correção 2026-08-29, evitava 10^129). Sem clamp, overflow silencioso.
9. **Borromean rompido** → `borromean_product == 0` dispara `SinthomeLevel3b.cut_via_sector16` (import lazy, ~0.56ms/ciclo). Se `sector16_transmutation` demorar 8.2s na primeira chamada, há latência de boot.
10. **Rizo-gate (|z| > 3.0)** → quando frio, usa correlação; quando quente, Granger completo O(N²·lag·n). Falha do `_refresh_rizomatic_latencies` deixa gate inerte (granger normal) — falha aberta (safe).

### 4.4 Recomendações de implementação imediata

1. Manter a política **try-Rust → fallback Python** como princípio de migração (zero deletion).
2. Adicionar parity tests Rust ↔ Python para cada hot path antes de remover qualquer fallback.
3. Tornar caminhos de arquivo configuráveis (`OMNIMIND_*_PATH`) para portabilidade entre VMs.
4. Implementar `kernel_nonbinary` (trits/Kleene/base-7) como crate separado sob `src/kernel/`, seguindo a estrutura dos 7 crates existentes.
5. Usar `nsh` (`NativeSharedWorkspace`) como substrato do módulo-sombra, escrevendo via `write_module_state` com TTL e modo shadow/apply.
6. Respeitar a política de auditoria do `DIRECTORY_CONTRACT.yaml`: nenhum módulo sem import estático descartado sem auditoria forense.
7. Sanitizar `reports_runtime/` antes de commits (AGENTS.md Regra 3).

---

**Fim do relatório Fase 1.** Todos os 5 arquivos do escopo foram lidos integralmente (10.809 linhas). O estudo está pronto para servir de base à Fase 2 (isolamento de hot paths e portação para Rust `kernel_compute`).