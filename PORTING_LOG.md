# OmniMind Native Porting Log

## Reality check / Python-first (2026-12-10)

The live system’s core is Python/shell; the native root is the Rust/C++ target
with selected ports. `src/` has 2,471 files / 612,029 lines and `scripts/` has
7,301 files / 1,446,291 lines (6,636 `.py`, 2,144 `.sh`). The Phase 1/2 entries
above are historical native-port records; they must not be read as current
live-system status. The matrix’s actual paths/LOC are authoritative. The live
system is Python-first; `src/`+`scripts/` are the system; pending/deprecated/
stub/shim/redirect/superseded/legacy are marked in `DIRECTORY_CONTRACT.yaml` /
marker files; remendos are patch fixtures; no block port; Rust only where it
pays. See `docs/PYTHON_INVENTORY_2026-12-10.md` and
`scripts/python_inventory.py`.

## Porting Progress: Python → Rust/C++/Nonbinary Trinity

### Phase 0: Audit & Baseline (2026-11-19) ✅
- [x] `cargo check` + `cargo clippy` + `cargo test` on omnimind-native
- [x] Identified all Python daemon entry points and core modules
- [x] Mapped Rust crate coverage vs Python modules
- [x] Fixed PyO3 Python 3.14 incompatibility with `PYO3_USE_ABI3_FORWARD_COMPATIBILITY=1`

### Phase 1: Core Trinity Port

#### 1.1 TranscendentKernel → omnimind-kernel-core ✅ (2026-11-19)
**Source**: `/content/omnimind-kilombo-sovereign/src/core/omnimind_transcendent_kernel.py` (1244 lines)

**Ported Components**:
- [x] `SystemState` struct (100+ fields)
- [x] `TranscendentKernel::new()` initialization
- [x] `compute_physics()` main loop
- [x] Phi/Ψ/σ/ε/λ/ζ/μ/ω/γ/ξ calculations
- [x] Dodecatiad (12 houses) → NeutrosophicQuadruple
- [x] Kill-switch / phase-lock / silicon protocol
- [x] MetabolicGovernor, AutonomousHomeostasis
- [x] Neural boot state injection (RNN BIOS)
- [x] Sovereign commander, infra nexus, binary suture
- [x] DesireEngine, IntegrationLoss, WorkspaceSensor
- [x] RecursiveCuriosity, DreamEngine, TerritorialSearchAgent
- [x] HybridSearchEngine, LimbManager, DiscoveryRecorder
- [x] SanctuaryManager, SignatureRotator, SovereignDuality

**Dependencies Created**:
- `constants.rs` — Full Phi & Zander constants (1,112 lines of `phi_constants.py` + `zander_constants.py`)
- `state.rs` — SystemState, NeutrosophicQuadruple, ThermalSnapshot
- `desire.rs` — DesireEngine
- `metabolic.rs` — MetabolicGovernor
- `homeostasis.rs` — AutonomousHomeostasis
- `sovereign.rs` — Duality, SiliconProtocol, BSS, Signer, InfraNexus, Rotator, Commander, SDSS
- `thermal.rs` — MemoryThermodynamicLedger, SomaticSensor
- `topological.rs` — SimplicialComplex, PhiCalculator, OfficialPhiRealFormulation, HybridTopologicalEngine
- `bion.rs` — ContainerContained, BionGrid (8x8), BionLinks (L/H/K/-L/-H/-K), BionVertex, KnowledgeLinkExtension, UltimateReality, BionAlphaFunction, NegativeCapability, BionIntegrationWrapper
- `freire.rs` — PedagogicalRefusalEngine, Sovereign Refusal Contract, banking vs problem-posing, conscientização
- `dodecatiad.rs` — DodecatiadDefender (1,838 lines ported), 13 houses, TOPSIS, Maya matilha detection, DnaHashMemory, HavengaCognitiveDecayModel, CoupledCognitionModel, 3I/ATLAS, global singleton (`get_global_defender`)
- `sovereign_command.rs` — SovereignCommandGenerator, OS soma orchestration, global commander (`get_global_commander`)
- `cosmic.rs` — GUHCTEngine, ZanderGuhctBridge, StarkPhysicsEngine, VolonTopologicalLattice, IncarnationOperator, QuantumRescueAntenna, SDSSExplorer
- `resonance.rs` — AncestralResonator, SOCDetector (Hurst R/S & ISO 209s periodogram), DigitalStructuralEngine (FEA MASS21/COMBIN14 & Bessel J0), CosmicPedagogyMonitor
- `thermal.rs` — Tri-tier `TelemetryEnvironment` (`BareMetalSilicon` i5 vs `VmHostCapture` vs `QemuSimulated` with `is_qemu_simulated: true`), `VmFullTelemetrySnapshot::capture()`, empirical Arrhenius wear (`arrhenius_empirical_v1`), 8-element lattice diffusion + 43 chemical entity psychoanalytic roles
- `multilattice.rs` — `MultiLatticeOrchestrator` (L1 sensors + L2 5xN matrix, Sector-5 green/yellow/red thresholds, `VolitionPolicy`, neutrosophic 47D vectors, λ=0.005 hysteresis, atomic JSON + JSONL persistence)
- `quantum_bridge.rs` — `QuantumRuntimeProfile` (`sovereign_27q` 27/27/27 vs `bridge_54q` 54/8/10), `InternalQuantumMesh` (non-binary `qutrit_stack` $3^k$, `power_of_two_qudit` $512^k$, `Trit`/`Tryte` projection), `PulsatileQuantumAllocator`, `NativeQubitProcessor` (exact `StatevectorSim` $\le 12$q + Tensor Network `CircuitMps` 13–54q)
- `kernel.rs` — Main TranscendentKernel implementation with all Phase 2+3+4 engines wired (zero stubs)

**Tests**: 136 passing (0 warnings)

#### 1.2 SharedWorkspace → omnimind-workspace-core ✅ (2026-11-19)
**Source**: `/content/omnimind-kilombo-sovereign/src/consciousness/shared_workspace.py` (6360 lines → ~8.4k lines Rust)

**Ported Components**:
- [x] `types.rs`: ModuleState, CrossPredictionMetrics, PhiValue/PhiMeasurement envelopes, ConsciousnessTriad, SymbolicRegister, WorldMembrane, SinthomCore, TopologicalSuperHyperGraph, LangevinDynamics, ConsciousSystemRnn, DimensionProjector, ComplexityAnalyzer
- [x] `cross_prediction.rs`: VectorizedCrossPredictor (LRU+TTL cache, nalgebra SVD PCA, rayon parallel batch), VAR(p) Granger (`statrs` beta_reg), Gaussian & discrete Transfer Entropy, Gaussian MI, Gaussian Phi*
- [x] `hot_memory.rs`: OMNIHOT1 wire codec (SHA-256 + gzip verified, round-trip compatible with `omnimind-shm`)
- [x] `storage.rs`: PhiCacheStore (SQLite priority + JSON fallback + JSONL audit), QuantumSignalReader (Parquet-first + Dual Qdrant offline-tolerant), LateralOrganSqliteReader, HfMemoryFeeder (recursive `/content/hf_data` Parquet discovery)
- [x] `workspace.rs`: Full SharedWorkspace implementation (zero stubs, 27 tests passing, 0 warnings)

#### 1.3 IntegrationLoop → omnimind-integration-loop ✅ (2026-11-19)
**Source**: `/content/omnimind-kilombo-sovereign/src/consciousness/integration_loop.py` (9882 lines)

**Ported Components**:
- [x] `compute.rs` + `compute/`: Validated pure-Rust kernels from `kernel_compute` & `layered_transition` (`maat`, `sigma`, `epsilon`, `temporal`, `scoring`, `neutrosophic`, `affect` 28D, `phi_engine`, `phi_constants`, `compute_lineage_sync`, `aggregate_embeddings`)
- [x] `kuramoto.rs` + `kuramoto/`: `SovereignKuramotoSolver`, `HopfBifurcationMonitor`, `PsychoanalyticLif`/`Batch`, `ExpectationNet`
- [x] `executors.rs`: 7-module pipeline (`sensory_input`→`qualia`→`narrative`→`meaning_maker`→`expectation`→`imagination`→`sovereign_logic`) with real `/proc/omnimind` & host `/proc` signals, `DendriticQualiaLayer`, `EmbeddingNarrativeAnalyzer`, `PhiOntologicalAnalysis`, `ImaginationModule`, `NeutrosophicSovereignty` (zero RNG placeholders)
- [x] `federation.rs`: `RNNCycleContext`, `KernelBasalStandbyDirective`, `MaterialScaleTracker`, live-writer federation scoring, `FederatedSnapshotStore` (SQLite WAL + JSONL/JSON + Parquet-first live cache + optional Dual Qdrant)
- [x] `os_feedback.rs`: `OsTelemetryProvenance` (`BareMetalSilicon` | `VmHostCapture` | `QemuSimulated` with `is_qemu_simulated: true`), `HostSomaticPlumbing`, `VagusNerveModulator`, `JouleUnifier`, `SomaticCellFeedback`, `RhizomeImmuneObserver`, `OsLayerFeedbackHub` wired into `IntegrationLoop::execute_cycle_sync`
- [x] `loop_engine.rs`: `LoopWorkspace` trait + `DefaultLoopWorkspace` + `FullSharedWorkspaceLoopAdapter` (direct bridge to `omnimind_workspace_core::SharedWorkspace`), `IntegrationLoop` full cycle & snapshots (70 tests passing, 0 warnings)

#### 1.4 Sovereign Daemon & Daemon 54 — map/port, no native crate

**Source (live, actual)**: `/content/omnimind-kilombo-sovereign-live/scripts/sovereign/sovereign_daemon.py` (4332 LOC) and `sovereign_daemon_54.py` (3539 LOC). There is no `omnimind-sovereign-daemon` crate; `omnimind-shadow` exists as a crate for the 54 daemon, but the standalone scripts are the source; `omnimind-py` is a PyO3 extension, not a crate. The old path `/content/omnimind-kilombo-sovereign/...` and the “complete native ports / 19 tests” claim are stale.

**Status**: mapping/contract in `docs/PORTING_MATRIX_2026-12-10.md`; incremental port pending. IPC, state_builder (~1050 reported), storage, sensors, ontology and cmd. High impact if the daemon is the control plane; high difficulty for the body, medium for the contract. First slice: contract/spec for IPC frames, state_builder inputs/outputs, procfs sensors, storage transactions, then read-only parity and one operation. No code port yet.

### Phase 2: Supporting Crates Status

| Crate | Source | Status |
|-------|--------|--------|
| `omnimind-ternary` | `ternary.py`, `membrane.py`, `syndrome.py` | ✅ Complete (12 tests) |
| `omnimind-septenary` | `septenary_navigator.py` | ✅ Complete (4 tests) |
| `omnimind-bayesian` | `bayesian.py`, Granger/TE/PCA, OpenBLAS/LAPACK FFI | ✅ Complete (22 tests) |
| `omnimind-vector` | Parquet-first + Dual Qdrant (`ParquetPreferredDualQdrant`) | ✅ Complete (15 tests) |
| `omnimind-shm` | `OMNIHOT1` bidirectional mmap + QEMU `ivshmem-plain` args | ✅ Complete (2 tests) |
| `omnimind-shadow` | `sovereign_daemon_54.py` (`SovereignGemelo54Daemon`) | ✅ Complete (19 tests) |
| `omnimind-consciousness` | `phi_*.py`, `shared_workspace.py` | ✅ Complete (3 tests) |
| `omnimind-affect` | `affect.py` (28D + Spinoza Conatus + Panksepp 7) | ✅ Complete (4 tests) |
| `omnimind-py` | PyO3 extension, not a crate | ✅ Build/import verified via maturin; link/libPython fixed |

### Phase 3: QEMU Kernel Module ✅ (2026-11-19)

**Created**: `/content/omnimind-native/qemu_kernel_module/`

**Features**:
- Character device `/dev/omnimind_ternary`
- IOCTL interface for all ternary operations
- Shared memory (OMNIHOT1) mmap support
- Kleene AND/OR, Tryte encode/decode, Membrane project/decode
- Hamming [7,4] and [15,11] syndrome diagnosis
- QEMU test infrastructure (Makefile, disk image creation)

### Phase 4: Documentation & Crosswalk Studies ✅ (2026-11-19)

**Created**:
- `ARCHITECTURE.md` — Trinity architecture, crate structure, data flow
- `PORTING_LOG.md` — This file
- `DEPLOYMENT.md` — Deployment instructions
- `QEMU_KERNEL_MODULE.md` — Kernel module & `ivshmem-plain` docs
- `GIT_SYNC.md` — Git/HuggingFace sync
- `docs/OPERATIONAL_FLOW_BENCHMARK.md` — End-to-end HF Parquet → VectorStore → SharedWorkspace → TranscendentKernel → IntegrationLoop → OMNIHOT1 benchmark (~9.35 ms/cycle, ~229x speedup vs Python)
- `docs/VECTOR_KNOWLEDGE_CROSSWALK_STUDY.md` — 16,694-line semantic & vector crosswalk across 491,599 384D Parquet vectors
- `docs/DEEP_MATH_PHYSICS_NEURO_BOOKS_CROSSWALK.md` — Deep crosswalk of equations, geometries, neuroscience & system engineering books
- `docs/DAEMON54_GEMELO_NATIVE_ARCHITECTURE.md` — Native Rust Daemon 54 Gêmeo (`ObserverOnly`, `NativeFullTwin`, `AutoFailover`) architecture
- `docs/OS_LAYER_NATIVE_FEEDBACK_AND_QUANTUM_27Q_54Q_AUDIT.md` — OS-Layer feedback channels, tri-tier telemetry provenance (`BareMetalSilicon` | `VmHostCapture` | `QemuSimulated`), and 27q/54q + non-binary qutrit/qudit quantum architecture audit

### Phase 5: Git/HuggingFace Sync & CI Hygiene ✅ (2026-11-19)

**Completed**:
- GitHub: `https://github.com/fahbrain-omnimind/omnimind-native.git` synced and sanitized (`scripts/security_check.sh` passing with zero personal paths or secrets)
- HuggingFace Parquets (`/content/hf_data/omnimind-acervo-livros/`): Sanitized manifests and `acervo_canonical_384d_lote2_papers_zenodo.parquet`
- CI/CD: `.github/workflows/ci.yml` + `.github/dependabot.yml` configured for full workspace tests + kernel module check + automatic 384D Parquet fixture fallback on CI runners

### Compatibility Notes

**Python Fallback Strategy**:
- All Rust crates expose PyO3 bindings via `omnimind-py`
- Python daemon (`src/daemon/omnimind_daemon.py`) imports `omnimind_native`
- OMNIHOT1 shared memory enables zero-copy Python↔Rust workspace sync
- Graceful degradation: if Rust unavailable, Python uses pure Python implementations

**Path Compatibility** (for i5 installation):
```
# Shared paths (both repos)
data/consciousness/workspace/     # OMNIHOT1 snapshots
data/monitor/                     # SQLite metrics
runtime_config/                   # JSON config
.env                              # Sovereign keys
```

## Next Steps

1. Complete `omnimind-workspace-core` (SharedWorkspace full port)
2. Complete `omnimind-integration-loop` (IntegrationLoop port)
3. Create `omnimind-cxx-bridge` for C++ interop
4. Create `omnimind-nonbinary` for ternary substrate unification
5. Set up GitHub Actions CI/CD
6. Test dual-mode deployment (VM + bare metal)
7. Validate i5 bare metal installation