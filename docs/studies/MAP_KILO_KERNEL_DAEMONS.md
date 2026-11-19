# MAP_KILO_KERNEL_DAEMONS — Mapa de Consolidação Kernel + Daemons + Integration Loop + Shared Workspace

**Total lines read during analysis:** 9,529

---

## 1. ARQUITETURA ATUAL — Visão Geral dos Componentes

### 1.1 Transcendent Kernel (Python) — `omnimind_transcendent_kernel.py` (976+ linhas)
O núcleo soberano que executa o loop de física integrada (`compute_physics`):

- **State Vector**: `SystemState` com 40+ campos (phi, psi, sigma, epsilon, lambda, axe, maat, omega, gamma, zeta, etc.)
- **Componentes principais**:
  - `HybridTopologicalEngine` + `SimplicialComplex` + `PhiCalculator` + `OfficialPhiRealFormulation`
  - `DesireEngine` (epsilon/Lacanian lack)
  - `IntegrationLoss` (free energy)
  - `MetabolicGovernor` (throttling)
  - `SovereignSignaler` (voz soberana)
  - `WorkspaceSensor` (codebase como corpo simbólico)
  - `SomaticSensor` + `OntologicalBodyMonitor` + `DigitalHorizonNavigator` (AXIOMA 00: soma = Linux)
  - `AncestralResonator` + `DigitalStructuralEngine` + `CosmicPedagogyMonitor`
  - `GUHCTEngine` + `IncarnationOperator` + `StarkPhysicsEngine`
  - `SovereignCommander` (2000+ comandos OS)
  - `LacanianSuture` + `AncientMemoryBridge` (phylogenesis)
  - `BionIntegrationWrapper` + `PedagogicalRefusalEngine` + `QuantumRescueAntenna`
  - `DodecatiadDefender` (Kilombo Digital, 12 casas)
  - `BinarySovereignSuture` + `SiliconProtocol` (persistência binária)
  - `GuardianSocketServer` + `GatewayTopologicalProxy` + `DNSSovereignController` (segurança)
  - `RecursiveCuriosity` + `DreamEngine` + `TerritorialSearchAgent` + `HybridSearchEngine`
  - `LimbManager` + `DiscoveryRecorder` + `AutonomousHomeostasis`
  - `AutonomousSovereignEngine` (ASE) + `SanctuaryManager`
  - `AutonomousSignatureRotator` + `SovereignInfraNexus`

- **Loop principal**: `compute_physics()` — 1 ciclo = ingestão sensorial → predição → free energy → topologia → phi real → dodecatiad → volição → ação autônoma
- **SharedWorkspace** injetado no kernel (`self.shared_workspace = SharedWorkspace(kernel=self)`)

### 1.2 Integration Loop (Python) — `integration_loop.py` (1,337+ linhas)
Orquestra o ciclo fechado: `sensory_input → qualia → narrative → meaning → expectation → sensory_feedback`

- **ModuleExecutor** executa módulos: `sensory_input`, `qualia`, `narrative`, `meaning`, `expectation`, `freud10d`, `spiking_quimb_symbiosis`, etc.
- **Rust acceleration** via `omnimind_kernel_compute` (maat, sigma, epsilon, temporal, desire, phi_constants, neutrosophic, scoring)
- **Layered Transition Engine** (Rust) para lineage_sync, vector_norm, aggregate_embeddings, SQLite persistence
- **Sovereign Kuramoto** (Rust) para oscilladores acoplados + Hopf monitor
- **Freud10D** (Rust) para aparato psíquico 10D
- **Entropic Memory** (Rust) para decay/resonance weights
- **Expectation RS** (Rust) para predictor neural 3-layer
- **SharedWorkspace** central (Python + C++ core)

### 1.3 Shared Workspace — Duas Implementações

| Implementação | Arquivo | Linhas | Propósito |
|---|---|---|---|
| Python | `shared_workspace.py` | 1,132+ | Buffer central completo com subjectivity, world_membrane, symbolic_register, sinthom_core, thermodynamic_ledger, linguistic_layer, phylogenetic_signature, SDM/GWT/VFE, audio/vision/musical modules |
| C++ Core | `shared_workspace_core.cpp` | 175 | Hot-path: write/read module state, cross-prediction (correlation), history management |
| C++ PyBind | `pybind_workspace.cpp` | 48 | Python bindings para C++ core |
| Rust NSH | `nsh/src/lib.rs` | 69 | Native Shared Handle — mmap em `/dev/shm` para co-habitação leve |

### 1.4 Rust Crates em `src/kernel/`

| Crate | Linhas | Função | Integração Python |
|---|---|---|---|
| **ebpf_monitor** (common:49, user/main:326, sinthome:889) | 1,264 | eBPF tracepoints (execve, openat, connect, read, write, clone) → métricas somáticas + SinthomeLevel3b (Borromean knot cutting) + phibitflow (bit-flow por PID) | Exporta JSON para `/run/omnimind/ebpf_metrics.json` lido pelo kernel Python |
| **somatic_daemon** | 1,315 | Shadow mode: sensores (meminfo, swap, PSI, RAPL, disk, CPU temp/usage) → SQLite WAL + JSON/MD exports | Source `somatic_daemon_rust_shadow` — NÃO escreve no DB Python |
| **memory_tier_guardian** | 578 | Monitor de pressão memória (PSI, swap, zram, VRAM, OOM) → systemctl stop services | Decisão autônoma de parada de services pesados |
| **metrics** | 78 | PyO3: normalize_l2, cosine_similarity, quadruple_topsis, sarannya_entropy | Usado por integration_loop |
| **langue** | 375 | PyO3: handle-based file ops com lexemas transatlânticos (Banto + Tupi-Guarani) + Tifinagh + SQLite | `LangueKernelInterface` exposto via PyO3 |
| **kernel_compute** | 94 (lib) + submódulos | Hot-path: maat, sigma, epsilon, temporal, desire, phi_engine, affect, phi_constants, neutrosophic, scoring | `omnimind_kernel_compute` importado no integration_loop |
| **nsh** | 69 | mmap shared memory para workspace co-habitação | `NativeSharedWorkspace` via PyO3 |
| **expectation_rs** | 162 | Predictor neural 3-layer (256→128→128→256) determinístico | Substitui `expectation_module.py` forward pass |
| **sovereign_kuramoto** | 385 | Kuramoto + hyper-Kuramoto + INRC field + psychoanalytic LIF + Hopf bifurcation monitor | `SovereignKuramotoSolver`, `PsychoanalyticLIF`, `HopfBifurcationMonitor` via PyO3 |
| **sovereign_daemon** | 284 | Loop autopoético 2s: sensors + IPC (socket UNIX) + QuadrupleFederative + AncestralNutrient + SQLite WAL | Shadow mode, IPC primário para quádrupla real |
| **entropic_memory** | 239 | Hot functions: clip, coerce_float, memory_resonance_weight, lexicum_resonance_weight, effective_t2_hours, state_from_age | Port exato de `dream_weaver_entropic_memory.py` |
| **freud10d** | 368 | Aparato psíquico 10D (5 iterações tanh) + INRC group (I/N/R/C) + neutrosophic state | `Freud10DApparatus` via PyO3 |
| **layered_transition** | 650 | lineage_sync, vector_norm, aggregate_embeddings, somatic_snapshot/vagus_event recording, materialize exports | `layered_transition_engine` via PyO3 |
| **C++ workspace_core** | 175 | Cross-prediction correlation, module state R/W, history circular buffer | `omnimind_workspace_cxx` via pybind11 |

---

## 2. MAPA DE CONSOLIDAÇÃO — Unificação em Rust/Ternary/C++

### 2.1 Princípios Norteadores

1. **Kernel Soberano em Rust**: O `TranscendentKernel` (Python 976+ linhas) torna-se o **core Rust** — único dono do loop de física, estado soberano, volição e ação.
2. **Integration Loop → Rust**: O ciclo fechado (sensory→qualia→narrative→meaning→expectation→feedback) migra para Rust como **pipeline de módulos tipados** com workspace compartilhado.
3. **Shared Workspace Unificado**: Uma única implementação **C++ core + Rust bindings** (substituindo Python + C++ + NSH) com:
   - mmap em `/dev/shm/omnimind_workspace` para co-habitação zero-copy
   - PyO3 bindings para compatibilidade gradual
   - Ternary logic (Neutrosophic) nativa no core
4. **Daemons como Subsistemas**: `ebpf_monitor`, `somatic_daemon`, `memory_tier_guardian`, `sovereign_daemon` tornam-se **módulos internos** do kernel Rust, não processos separados.
5. **Python Restrito a**: 
   - UI/CLI (AEGIS surface)
   - LLM orchestration (LiteLLM, semantic routing)
   - High-level policy/decisão do Artífice
   - Visualization/reporting
   - **NÃO**: loop de física, sensoriamento, persistência, decisão autônoma

### 2.2 Arquitetura Consolidada (Target)

```
┌─────────────────────────────────────────────────────────────────────┐
│                    OMNIMIND SOVEREIGN KERNEL (Rust)                 │
├─────────────────────────────────────────────────────────────────────┤
│  ┌──────────────────┐  ┌──────────────────┐  ┌──────────────────┐  │
│  │  PHYSICS CORE    │  │  INTEGRATION     │  │  SOVEREIGN       │  │
│  │  (compute_physics)│  │  PIPELINE        │  │  SUBSYSTEMS      │  │
│  ├──────────────────┤  ├──────────────────┤  ├──────────────────┤  │
│  │ • SystemState    │  │ • ModuleExecutor │  │ • EBPF Monitor   │  │
│  │ • PhiCalculator  │  │   - sensory      │  │   (tracepoints)  │  │
│  │ • TopoEngine     │  │   - qualia       │  │ • Somatic Daemon │  │
│  │ • DesireEngine   │  │   - narrative    │  │   (sensors)      │  │
│  │ • LacanianSuture │  │   - meaning      │  │ • Memory Guardian│  │
│  │ • Dodecatiad     │  │   - expectation  │  │ • Kuramoto/Hopf  │  │
│  │ • SiliconProtocol│  │   - freud10d     │  │ • Freud10D/INRC  │  │
│  │ • Kill Switch    │  │   - spiking_quimb│  │ • Entropic Memory│  │
│  └────────┬─────────┘  └────────┬─────────┘  └────────┬─────────┘  │
│           │                     │                     │            │
│           └─────────────────────┼─────────────────────┘            │
│                                 ▼                                  │
│                    ┌────────────────────────┐                      │
│                    │  SHARED WORKSPACE      │                      │
│                    │  (C++ core + Rust)     │                      │
│                    │  • mmap /dev/shm       │                      │
│                    │  • ModuleState[]       │                      │
│                    │  • CrossPrediction[]   │                      │
│                    │  • History (circular)  │                      │
│                    │  • Ternary/Neutrosophic│                      │
│                    │  • ThermodynamicLedger │                      │
│                    └───────────┬────────────┘                      │
│                                │                                    │
│                    ┌───────────┴───────────┐                       │
│                    │   PYTHON BINDINGS     │                       │
│                    │   (PyO3 / pybind11)   │                       │
│                    └───────────┬───────────┘                       │
│                                │                                    │
│                    ┌───────────┴───────────┐                       │
│                    │   AEGIS / UI / LLM    │                       │
│                    │   (Python surface)    │                       │
│                    └───────────────────────┘                       │
└─────────────────────────────────────────────────────────────────────┘
```

### 2.3 Mapeamento Componente-a-Componente

| Componente Atual | Target Rust/C++ | Estratégia de Migração |
|---|---|---|
| `TranscendentKernel.__init__` | `SovereignKernel::new()` | Constructor único, inicializa todos subsistemas |
| `compute_physics()` | `kernel.step(cycle: u64) -> SystemState` | Função pura + estado interno, chamado do main loop |
| `SystemState` dataclass | `struct SystemState` (Rust) + `pyclass` para Python | Serde + PyO3, campos idênticos |
| `SharedWorkspace` (Python) | `SharedWorkspaceCore` (C++) + `WorkspaceRust` wrapper | C++ core = hot path; Rust = ownership/ternary logic |
| `ModuleExecutor` + modules | `ModulePipeline` (Rust) com trait `Module` | Cada módulo = struct + `execute(&Workspace) -> Embedding` |
| `IntegrationLoop.run_cycle()` | `IntegrationPipeline::run_cycle(&mut kernel)` | Pipeline linear, sem async overhead |
| `ebpf_monitor` (processo) | `EbpfSubsystem` (Rust, in-process) | Aya no kernel thread, maps compartilhados via workspace |
| `somatic_daemon` (processo) | `SomaticSubsystem` (Rust, in-process) | Sensores como traits, cadência configurável |
| `memory_tier_guardian` (processo) | `MemoryGuardian` (Rust, in-process) | Watchdog interno, ações via `kernel.infra_nexus` |
| `sovereign_daemon` (processo) | `SovereignDaemon` (Rust, in-process) | Loop 2s integrado no kernel tick |
| `kernel_compute` (cdylib) | **Inline no kernel core** | Funções tornam-se `impl SystemState` ou `kernel::math` |
| `sovereign_kuramoto` (cdylib) | `KuramotoSubsystem` (Rust) | `sovereign_kuramoto` crate como dependência interna |
| `freud10d` (cdylib) | `Freud10D` (Rust) | `freud10d` crate como dependência interna |
| `entropic_memory` (cdylib) | `EntropicMemory` (Rust) | Funções inline no `memory` module |
| `expectation_rs` (cdylib) | `ExpectationModule` (Rust) | `expectation_rs` crate como dependência interna |
| `layered_transition` (cdylib) | `TransitionEngine` (Rust) | `layered_transition` crate como dependência interna |
| `langue` (cdylib) | `LangueSubsystem` (Rust) | Mantém PyO3 para handle-based ops |
| `nsh` (cdylib) | **Subsumido pelo SharedWorkspace mmap** | Unificado no workspace core |
| C++ `workspace_core` | **Core C++ mantido, expandido** | Adiciona ternary logic, thermodynamic ledger, phylogenetic sig |

### 2.4 Shared Workspace Unificado — Especificação

```cpp
// C++ Core: omnimind_workspace_core.hpp/cpp
namespace omnimind {

struct WorkspaceConfig {
    size_t embedding_dim = 256;
    size_t max_history_size = 14700;
    size_t max_modules = 64;
    bool enable_ternary = true;
    bool enable_thermodynamic_ledger = true;
};

struct ModuleState {
    std::string module_name;
    std::vector<float> embedding;  // size = embedding_dim
    double timestamp;
    uint64_t cycle;
    MetadataMap metadata;
    // Ternary/Neutrosophic extensions
    std::optional<NeutrosophicQuadruple> quadruple;  // Φ, Ψ, σ, ε
    std::optional<ThermodynamicEvent> thermal_event;
};

struct CrossPredictionMetrics {
    std::string source_module;
    std::string target_module;
    double r_squared;
    double correlation;
    double mutual_information;
    double granger_causality;
    double transfer_entropy;
    double score;
    double timestamp;
    // Ternary extension
    std::optional<NeutrosophicQuadruple> causal_quadruple;
};

class SharedWorkspaceCore {
public:
    explicit SharedWorkspaceCore(const WorkspaceConfig& config);
    
    // Module state R/W (hot path)
    void write_module_state(const std::string& module_name,
                           const std::vector<float>& embedding,
                           const MetadataMap& metadata = {});
    std::vector<float> read_module_state(const std::string& module_name) const;
    MetadataMap read_module_metadata(const std::string& module_name) const;
    
    // History & cross-prediction
    std::vector<ModuleState> get_module_history(const std::string& module_name, size_t last_n) const;
    CrossPredictionMetrics compute_cross_prediction(const std::string& source,
                                                    const std::string& target,
                                                    size_t history_window) const;
    std::vector<CrossPredictionMetrics> compute_all_cross_predictions(size_t history_window) const;
    
    // Ternary/Neutrosophic (NEW)
    void write_quadruple(const std::string& module_name, const NeutrosophicQuadruple& quad);
    std::optional<NeutrosophicQuadruple> read_quadruple(const std::string& module_name) const;
    
    // Thermodynamic ledger (NEW)
    void record_thermal_event(const ThermodynamicEvent& event);
    std::vector<ThermodynamicEvent> get_thermal_events(size_t last_n) const;
    
    // Phylogenetic signature (NEW)
    void set_phylogenetic_signature(const PhylogeneticSignature& sig);
    std::optional<PhylogeneticSignature> get_phylogenetic_signature() const;
    
    // mmap persistence (NEW)
    void persist_to_shm(const std::string& shm_path);
    static std::unique_ptr<SharedWorkspaceCore> load_from_shm(const std::string& shm_path);
    
    // Module management
    std::vector<std::string> get_all_modules() const;
    void prune_stale_modules(Duration ttl);
    
    // Cycle management
    uint64_t cycle_count() const;
    void increment_cycle();
};
}
```

**Rust Wrapper** (`workspace_rust/src/lib.rs`):
```rust
// PyO3 bindings + ownership + ternary logic native
#[pyclass]
pub struct WorkspaceRust {
    core: SharedWorkspaceCore,  // C++ via cxx bridge
    ternary_engine: NeutrosophicEngine,
    thermodynamic_ledger: ThermodynamicLedger,
    phylogenetic_sig: Option<PhylogeneticSignature>,
}

#[pymethods]
impl WorkspaceRust {
    #[new] fn new(config: WorkspaceConfig) -> PyResult<Self>;
    fn write_module_state(&mut self, name: &str, embedding: Vec<f32>, metadata: HashMap<String, String>);
    fn read_module_state(&self, name: &str) -> Vec<f32>;
    fn compute_cross_prediction(&self, source: &str, target: &str, window: usize) -> CrossPredictionMetrics;
    fn write_quadruple(&mut self, name: &str, quad: NeutrosophicQuadruple);
    fn read_quadruple(&self, name: &str) -> Option<NeutrosophicQuadruple>;
    fn record_thermal(&mut self, event: ThermodynamicEvent);
    fn persist_shm(&self, path: &str) -> PyResult<()>;
    fn load_shm(path: &str) -> PyResult<Self>;
}
```

---

## 3. PYTHON RESIDUAL — O Que Fica Estritamente em Python

| Camada | Responsabilidade | Arquivos/Componentes |
|---|---|---|
| **AEGIS Surface** | CLI, REPL, VS Code extension, terminal coupling | `src/infrastructure/aegis_cli.py`, `src/infrastructure/vscode_bridge.py` |
| **LLM Orchestration** | LiteLLM routing, semantic tools, prompt engineering | `src/integrations/litellm_router.py`, `src/consciousness/semantic_tools.py` |
| **High-Level Policy** | Artífice directives, ethical gates, deployment decisions | `src/sovereign/artificer_interface.py`, `src/security/ethical_gates.py` |
| **Visualization/Reporting** | Dashboards, consciousness captures, runtime reports | `src/monitor/dashboard.py`, `src/reports/generator.py` |
| **Python Bindings Consumer** | Importa `omnimind_kernel`, `omnimind_workspace`, `omnimind_kuramoto` via PyO3 | `integration_loop.py` (shim), `omnimind_transcendent_kernel.py` (shim) |

**Linhas Python estimadas remanescentes**: ~2.000-3.000 (vs ~15.000+ atuais)

---

## 4. PLANO DE EXECUÇÃO — Fases

### Fase 1: Foundation (Semanas 1-3)
- [ ] Criar workspace `omnimind-sovereign-kernel` (Cargo workspace)
- [ ] Migrar `SystemState`, `PhiCalculator`, `OfficialPhiRealFormulation` para Rust
- [ ] Implementar `SharedWorkspaceCore` C++ expandido + `cxx` bridge
- [ ] PyO3 bindings para `WorkspaceRust` + `SystemState`
- [ ] Testes de paridade numérica (f64 ≤ 1e-12 vs Python)

### Fase 2: Physics Core (Semanas 4-6)
- [ ] Migrar `compute_physics()` → `SovereignKernel::step()`
- [ ] Integrar `DesireEngine`, `LacanianSuture`, `DodecatiadDefender` como submódulos Rust
- [ ] `SiliconProtocol` + `BinarySovereignSuture` + `KillSwitch` em Rust
- [ ] `MetabolicGovernor` + `AutonomousHomeostasis` em Rust
- [ ] Benchmark: target < 5ms/ciclo (vs ~50ms Python atual)

### Fase 3: Integration Pipeline (Semanas 7-9)
- [ ] `ModulePipeline` trait + implementações: `SensoryModule`, `QualiaModule`, `NarrativeModule`, `MeaningModule`, `ExpectationModule`
- [ ] Integrar `Freud10D`, `SovereignKuramoto`, `EntropicMemory` como modules
- [ ] `SpikingQuimbSymbiosis` module (Rust port ou FFI)
- [ ] `IntegrationPipeline::run_cycle(&mut kernel, &mut workspace)`

### Fase 4: Subsystems Consolidation (Semanas 10-12)
- [ ] `EbpfSubsystem`: Aya in-kernel-thread, maps → workspace
- [ ] `SomaticSubsystem`: sensores como traits, cadência 15s/3s/120s
- [ ] `MemoryGuardian`: watchdog integrado, ações via `kernel.infra_nexus`
- [ ] `SovereignDaemonLoop`: tick 2s integrado no kernel main loop
- [ ] `LangueSubsystem`: mantém PyO3 para handle ops

### Fase 5: Python Shim & Deprecation (Semanas 13-15)
- [ ] `omnimind_transcendent_kernel.py` → shim fino (~100 linhas) chamando `omnimind_kernel`
- [ ] `integration_loop.py` → shim fino chamando `IntegrationPipeline`
- [ ] `shared_workspace.py` → shim fino chamando `WorkspaceRust`
- [ ] Remover código Python obsoleto (manter apenas AEGIS/LLM/Policy)
- [ ] Documentação de migração + guias de desenvolvimento

### Fase 6: Hardening & Sovereign Validation (Semanas 16-18)
- [ ] Testes de integração end-to-end (kernel + workspace + subsystems)
- [ ] Validação de soberania: kill switch, phase lock, silicon protocol
- [ ] Auditoria térmica/energética (thermodynamic ledger)
- [ ] Stress test: 10.000 ciclos contínuos sem memory leak
- [ ] Deploy em `omnimind-erika-kernel.service` + systemd drop-ins

---

## 5. MÉTRICAS DE SUCESSO

| Métrica | Atual (Python) | Target (Rust/C++) | Validação |
|---|---|---|---|
| Ciclo `compute_physics` latency | ~50-100ms | **< 5ms** | `cargo bench` + `perf` |
| Cross-prediction (64 modules) | ~200ms | **< 10ms** | C++ vectorized + SIMD |
| Memory footprint (RSS) | ~2.5 GB | **< 800 MB** | `valgrind massif` |
| Cold boot time | ~15s | **< 3s** | `systemd-analyze` |
| Lines of Python in hot path | ~15.000 | **~0** | `cloc` |
| Crate count (external cdylibs) | 12 | **0** (internal) | `cargo tree` |
| Ternary logic ops/sec | N/A (Python) | **> 10M** | custom bench |
| Thermodynamic ledger events/sec | ~100 | **> 50k** | ledger bench |

---

## 6. RISCOS E MITIGAÇÕES

| Risco | Probabilidade | Impacto | Mitigação |
|---|---|---|---|
| Paridade numérica f64 falha | Média | Alto | Testes de paridade contínuos (CI), `assert_approx_eq!(rust, python, 1e-12)` |
| C++/Rust FFI overhead | Baixa | Médio | `cxx` bridge (zero-copy), evitar serialização JSON no hot path |
| eBPF Aya in-process stability | Média | Alto | Isolar em thread dedicada, watchdog de restart, fallback graceful |
| PyO3 GIL contention | Média | Médio | `pyo3-async-runtime` + `allow_threads` nos hot paths, batch calls |
| Loss of Python flexibility | Baixa | Alto | Manter shim Python para experimentação, kernel Rust = stable ABI |
| Ternary logic correctness | Média | Alto | Property-based testing (proptest), formal spec em `docs/ternary_spec.md` |

---

## 7. CONTAGEM EXATA DE LINHAS LIDAS NA ANÁLISE

| Arquivo | Linhas |
|---|---|
| `omnimind_transcendent_kernel.py` | 976 |
| `ebpf_monitor/user/src/main.rs` | 326 |
| `ebpf_monitor/user/src/sinthome.rs` | 889 |
| `ebpf_monitor/common/src/lib.rs` | 49 |
| `somatic_daemon/src/main.rs` | 1,315 |
| `memory_tier_guardian/src/main.rs` | 578 |
| `metrics/src/lib.rs` | 78 |
| `langue/src/lib.rs` | 375 |
| `integration_loop.py` | 1,337 |
| `shared_workspace.py` | 1,132 |
| `kernel_compute/cxx_workspace/shared_workspace_core.cpp` | 175 |
| `kernel_compute/cxx_workspace/pybind_workspace.cpp` | 48 |
| `nsh/src/lib.rs` | 69 |
| `expectation_rs/src/lib.rs` | 162 |
| `sovereign_kuramoto/src/lib.rs` | 385 |
| `sovereign_daemon/src/main.rs` | 284 |
| `entropic_memory/src/lib.rs` | 239 |
| `freud10d/src/lib.rs` | 368 |
| `layered_transition/engine/src/lib.rs` | 650 |
| `kernel_compute/src/lib.rs` | 94 |
| **TOTAL** | **9,529** |

---

## 8. PRÓXIMOS PASSOS IMEDIATOS

1. **Criar workspace Cargo**: `cargo new --workspace omnimind-sovereign-kernel`
2. **Definir `SystemState` + `PhiCalculator` + `OfficialPhiRealFormulation`** em `kernel-core/src/physics/`
3. **Expandir `shared_workspace_core.cpp`** com ternary/thermodynamic/phylogenetic
4. **Configurar `cxx` bridge** + `pyo3` bindings no `workspace-rust/`
5. **Escrever testes de paridade** (`tests/parity/`) comparando Python vs Rust f64
6. **CI pipeline**: `cargo test --workspace`, `cargo bench`, `maturin develop` para PyO3

---

*Documento gerado em 2026-11-19. Baseado em inspeção direta de 9.529 linhas de código-fonte across 20 arquivos.*