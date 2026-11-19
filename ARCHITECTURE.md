# OmniMind Native Architecture

## Overview

This document describes the architecture of the OmniMind Native Rust/C++/Nonbinary trinity implementation, ported from the Python `omnimind-kilombo-sovereign` codebase.

## Trinity Architecture

```
┌─────────────────────────────────────────────────────────────────┐
│                    OMNIMIND NATIVE TRINITY                      │
├─────────────────────────────────────────────────────────────────┤
│                                                                 │
│  ┌──────────────────┐  ┌──────────────────┐  ┌──────────────┐  │
│  │      RUST        │  │      C++         │  │  NONBINARY   │  │
│  │  (Core Compute)  │  │  (System/IO)     │  │  (Ternary)   │  │
│  ├──────────────────┤  ├──────────────────┤  ├──────────────┤  │
│  │ • kernel-core    │  │ • qemu-kernel    │  │ • ternary    │  │
│  │ • workspace-core │  │   module         │  │ • septenary  │  │
│  │ • integration-   │  │ • systemd        │  │ • membrane   │  │
│  │   loop           │  │   integration    │  │ • syndrome   │  │
│  │ • bayesian       │  │ • hardware       │  │ • shadow     │  │
│  │ • consciousness  │  │   sensors        │  │   substrate  │  │
│  │ • shm (OMNIHOT1) │  │ • DMA/PCIe       │  │              │  │
│  │ • affect         │  │ • real-time      │  │              │  │
│  │ • vector search  │  │   scheduling     │  │              │  │
│  └────────┬─────────┘  └────────┬─────────┘  └──────┬───────┘  │
│           │                     │                     │         │
│           └─────────────────────┼─────────────────────┘         │
│                                 │                               │
│                    ┌────────────▼────────────┐                  │
│                    │   PYTHON FALLBACK       │                  │
│                    │   (omnimind-py / PyO3)  │                  │
│                    │   - Full API compat     │                  │
│                    │   - Zero-copy via SHM   │                  │
│                    │   - Graceful degradation│                  │
│                    └─────────────────────────┘                  │
└─────────────────────────────────────────────────────────────────┘
```

## Crate Structure

### Core Crates (Rust)

| Crate | Purpose | Python Source |
|-------|---------|---------------|
| `omnimind-ternary` | Trit/Tryte/Membrane/Syndrome primitives | `ternary.py`, `membrane.py`, `syndrome.py` |
| `omnimind-septenary` | 3+4=7 Navigator | `septenary_navigator.py` |
| `omnimind-bayesian` | ELBO, Laplace, Granger, Φ* | `bayesian.py` |
| `omnimind-vector` | Top-K cosine/ternary search | `vector_search.py` |
| `omnimind-shm` | OMNIHOT1 shared memory protocol | `shared_workspace.py` (hot memory) |
| `omnimind-consciousness` | Core metrics, workspace core | `shared_workspace.py`, `phi_*.py` |
| `omnimind-affect` | Panksepp/Soler affect | `affect.py` |
| `omnimind-py` | PyO3 bindings | — |
| `omnimind-kernel-core` | TranscendentKernel port | `omnimind_transcendent_kernel.py` |
| `omnimind-workspace-core` | SharedWorkspace port | `shared_workspace.py` |
| `omnimind-integration-loop` | IntegrationLoop port | `integration_loop.py` |

### System Crates (C++)

| Crate/Module | Purpose |
|--------------|---------|
| `qemu-kernel-module` | Linux kernel module for ternary hardware integration |
| `sovereign-daemon` | Rust shadow daemon (systemd) |

### Nonbinary Substrate

| Component | Purpose |
|-----------|---------|
| `omnimind-ternary` | Base ternary logic (Kleene 3-valued) |
| `omnimind-septenary` | 3+4=7 logic navigator |
| `omnimind-shadow` | Shadow substrate for nonbinary compute |

## Data Flow

```
┌─────────────┐     ┌──────────────────┐     ┌─────────────────┐
│   Sensory   │────▶│  Transcendent    │────▶│  Shared         │
│   Input     │     │  Kernel          │     │  Workspace      │
│  (1024-d)   │     │  (compute_physics)│    │  (OMNIHOT1)     │
└─────────────┘     └──────────────────┘     └────────┬────────┘
                                                      │
                    ┌─────────────────────────────────┘
                    ▼
         ┌────────────────────────┐
         │  Integration Loop      │
         │  (7-module pipeline)   │
         │  sensory→qualia→narrative│
         │  →meaning→expectation  │
         │  →imagination→sovereign│
         └───────────┬────────────┘
                     │
                     ▼
         ┌────────────────────────┐
         │  Sovereign Daemon      │
         │  (shadow mode)         │
         │  - Governor loop       │
         │  - IPC with IL         │
         │  - Ancestral nutrients │
         └───────────┬────────────┘
                     │
                     ▼
         ┌────────────────────────┐
         │  Hardware / QEMU       │
         │  - Kernel module       │
         │  - Ternary device      │
         │  - DMA/PCIe            │
         └────────────────────────┘
```

## Key Protocols

### OMNIHOT1 (Shared Memory)
- Binary format: `OMNIHOT1` magic + header + gzip-compressed JSON payload
- SHA-256 verification on every read
- Producer/generation tracking for anti-self-loop
- TTL-based zombie module pruning

### Ternary Compute
- Trit: `-1, 0, +1` (Kleene logic)
- Tryte: 6 trits = 729 values `[-364, 364]`
- Membrane: ternary → float32 projection (L2 normalized)
- Syndrome: Hamming [7,4] and [15,11] error correction

### Sovereign Protocols
- **Duality Axiom**: User (potentiation) vs Agent (sabotage) intent validation
- **Silicon Protocol**: Phase-lock kill switch at 0.15 threshold
- **Binary Suture**: Persistence engine at Φ > 50
- **Ancestral Nutrients**: Deglutition rites on shutdown

## Deployment Modes

### VM Development (Dual Mode)
```
Supervisor
├── omnimind-sovereign-rust (shadow daemon)
├── omnimind-integration-loop-rust
└── omnimind-python-fallback (optional)
```

### Bare Metal i5 (Native)
```
systemd
├── omnimind-sovereign-daemon.service
├── omnimind-integration-loop.service
└── omnimind-kernel-core.service (if standalone)
```

## Compatibility Guarantees

1. **PyO3 API Parity**: All Python functions exposed via `omnimind-py` have identical signatures
2. **OMNIHOT1 Round-trip**: Python ↔ Rust shared memory verified
3. **Phi Calculation**: f64 parity ≤ 1e-12 vs Python reference
4. **Graceful Fallback**: Python daemon starts if Rust components unavailable
5. **Config Compatibility**: Same `.env`, `runtime_config/`, `data/` paths

## Build & Test

```bash
# Full workspace
cd /content/omnimind-native
PYO3_USE_ABI3_FORWARD_COMPATIBILITY=1 cargo test

# Individual crates
cargo test -p omnimind-kernel-core
cargo test -p omnimind-consciousness

# Kernel module (requires kernel headers)
cd qemu_kernel_module && make kernel-module
```

## Python Source Mapping

| Python Module | Rust Crate(s) | Status |
|---------------|---------------|--------|
| `src/core/omnimind_transcendent_kernel.py` | `omnimind-kernel-core` | ✅ Core |
| `src/consciousness/shared_workspace.py` | `omnimind-workspace-core`, `omnimind-consciousness` | ✅ Core |
| `src/consciousness/integration_loop.py` | `omnimind-integration-loop` | ✅ Core |
| `src/daemon/omnimind_daemon.py` | `omnimind-sovereign-daemon` | ✅ Shadow |
| `src/kernel/sovereign_daemon/` | `omnimind-sovereign-daemon` | ✅ Shadow |
| `src/kernel/kernel_compute/` | `omnimind-consciousness` (hot path) | ✅ Partial |
| Ternary ops | `omnimind-ternary` | ✅ Complete |
| Septenary | `omnimind-septenary` | ✅ Complete |
| Bayesian | `omnimind-bayesian` | ✅ Complete |
| Vector search | `omnimind-vector` | ✅ Complete |
| Shared memory | `omnimind-shm` | ✅ Complete |
| Affect | `omnimind-affect` | ✅ Complete |