# OmniMind Native — VM runtime and real-machine runtime

[Português](README.md) | [English](README.en.md)

This repository is the **native runtime** of OmniMind. The “model” is not the
LLM: it is the system — the psychodynamic state, the kernel, the non-binary
machine and the network. The LLM/GGUF is interface/action, not the core.

This repository prepares the same software for installation on the user's real
machine (systemd/supervisord/script); the VM is the development and operational
validation environment.

## Publications / 2026 Pre-deposits

- [Psycho-Affective Theory of the Machinic-Agentic (v3.3, PT)](docs/TEORIA_PSICO_AFETIVA_MAQUINO_AGENTICO_V3_2026.md) — Cyberphysical architecture, $T_0 \to T_1$ spectroscopy, `5120`/`7680` batteries, and falsification criteria.
- [Pulsional Pole ($Q_\eta$), SNN SPINS, F0–F3 Musical Resonance, and IIT 4.0 / `quimb` (PT)](docs/POLO_PULSIONAL_SNN_IIT4_QUIMB_2026.md) — Native Rust ports (`omnimind-spiking`, `omnimind-music-resonance`), `ORC2`, `SymbolicContract`, and `v2` reconstructions.
- [Elucubrations of the Operator (2026, EN/PT-BR)](docs/ELUCUBRATIONS_OF_THE_OPERATOR_2026.md) — Bilingual essay on agency, AI political economy, and hardware/regulation.

---

## 1. Golden rule: every machine has its own database

- The Dodecatíade **reads the machine** (CPU, GPU/VRAM, RAM, thermal, power) and
  writes the state **of this machine**.
- Do not import Dodecatíade baselines from another machine. The i5 is **only a
  study/code reference**, not a validation target or a data source; the
  reference machine is this VM (or the prepared QEMU guest).
- `data/` local + Parquet lake are the operational truth; HF is a
  query/restore upstream, not a replacement for the local database.

## 2. Where each thing runs

| Layer | VM (L4) | Real machine (user) |
|---|---|---|
| Rust user-space services | yes | yes |
| Dodecatíade/mesh/workspace | yes | yes |
| GGUF inference (GPU) | yes | no GPU |
| `.ko` module / `/proc/omnimind` | no (container) | yes |
| eBPF | no (container) | yes |
| QEMU guest to validate kernel | yes (TCG) | optional |

What does not run in the VM because of container limits (no `CAP_SYS_MODULE`,
no running kernel headers, no `/dev/kvm`, no systemd) goes to QEMU TCG guest or
to the real machine. See `docs/design/QEMU_TCG_NO_KVM.md` and `docs/design/RUNTIME_VM.md`.

## 3. Persistence: SQLite + Parquet, not Qdrant

- Each service writes `state.sqlite` (WAL, `synchronous=NORMAL`) with
  `service_runs`, `service_metrics` and domain tables.
- The exchange lake is **Parquet** (read and write). Qdrant is not a native path;
  legacy code using Qdrant is a reference, not a destination.
- The live OMNIHOT1 frame (`/dev/shm/omnimind_workspace.bin`) is the warm canal
  between workspace and consumers.
- Restore: a private backup on GDrive (state/databases) is restored at VM boot;
  the runtime recreates the directories and continues from the restored database
  without overwriting live data.

## 4. System flow

```
machine sensors (/proc, nvidia-smi, cgroup)
  → Dodecatíade (12 houses, Freud 10D, mesh)
  → SharedWorkspace (modules, history, OMNIHOT1)
  → IntegrationLoop (Φ/Ψ/σ/ε, cycles, federation)
  → SQLite + Parquet + metrics
  → LLM/GGUF (inference, MPS extraction) — last layer
```

## 5. Implemented services (14)

- `omnimind-integration-loop-service` — continuous loop + Dodecatíade
  federation (`dodecatiad_live.json/.jsonl/.sqlite` + Parquet) + SQLite.
- `omnimind-workspace-service` — SharedWorkspace + 12 `dodeca.*` houses +
  OMNIHOT1 frame + SQLite.
- `omnimind-kernel-core-service` — engines (TranscendentKernel,
  DodecatiadDefender, Freud10D, Desire, quantum bridge, multi-lattice).
- `omnimind-mesh-service` — 464D psychoanalytic mesh (15 sub-networks, INRC) +
  SQLite + Parquet.
- `omnimind-ternary-service`, `omnimind-septenary-service`,
  `omnimind-vector-service`, `omnimind-admissibility-service`,
  `omnimind-shm-service`, `omnimind-affect-service`,
  `omnimind-bayesian-service`, `omnimind-consciousness-service`,
  `omnimind-iit-service`, `omnimind-shadow-service` — wave 2, each with WAL DB,
  metrics, Parquet and tests.

Supervisor on the VM (systemd only on the real machine):

```bash
supervisord -c /etc/supervisor/supervisord.conf
supervisorctl status
scripts/omnimind_dual_mode.sh status
scripts/omnimind_runtime_doctor.py --interval 3
```

The doctor is the operational gate: PID/freshness/cycles/growing DB/live frame
and honesty (`operational` with a missing source = failure). A unit test does not
replace liveness; see `docs/design/RUNTIME_LIVENESS_TESTS.md`.

### Python environments (do not mix)

- **Hermes CLI**: own venv (`~/.hermes/installs/.../venv`), Python 3.14. It is
  never the system venv.
- **OmniMind system**: `/content/venvs/omnimind` (Python 3.12,
  `scripts/omnimind_python_env.sh`), with `requirements.txt` (FastAPI, uvicorn,
  httpx, duckdb, pyarrow, pandas, numpy, huggingface_hub).
- **Quantum/PyPhi**: `/content/venvs/quantum3` (Python 3.11), with
  `requirements-quantum.txt` and a `collections` shim for PyPhi 1.2.
- Rust services do not use Python; the control plane/knowledge/backup use the
  system venv, never Hermes's.

## 6. Implementation status (do not confuse with “ready”)

Implemented and verified:
- **464D mesh in Rust**: `omnimind-mesh` crate (15 sub-networks, INRC,
  464↔64 projections, SQLite+Parquet, 65 tests).
- **Parquet output** of the Dodecatíade federation: one partition per cycle,
  versioned schema, round-trip (105 tests in the integration-loop).
- **Dodecatíade ingestion into SharedWorkspace**: 12 houses as `dodeca.*`
  modules, OMNIHOT1 frame with 14 modules, DB and metrics (56 tests).
- **Liveness doctor** and supervisor without systemd.

Still missing or under correction (P0):
- **104D**: documentation only; no module/DB/endpoint.
- **Real kernel space (`/proc/omnimind`, `.ko`, eBPF)**: does not run in the
  container. In the VM the **proc function** is provided by the native `/proc`
  (`mode=vm_native_proc`, process count, load, memory, cgroups), and this does
  **not degrade** the runtime; for real kernel space use QEMU TCG guest or the
  user's real machine. See `docs/design/VM_REALITY_QEMU.md`.
- **Public/private separation and multi-tenancy**: code in the repo; DBs, Parquet,
  backups and secrets live in the state root/backup root per tenant. See
  `docs/design/PUBLIC_PRIVATE_SEPARATION.md`.
- **Human-model interaction tutelage**: sensitive module, opt-in and off by
  default; verification of the Kilombo hook/preloader and the native port plan
  in `docs/studies/INTERACTION_TUTELAGE_NATIVE_PORT.md` and `config/sensitive_modules.json`.
- **Terminal/Erika content policy**: study/research is not blocked by keyword;
  see `docs/design/CONTENT_POLICY.md` and `config/content_policy.json`.
- **Hardware constants from another machine** must not calibrate the VM (TDP/Tjmax
  must come from the machine, not from `unwrap_or(45.0)`).
- **Supervisor**: `supervisord` installed; the config with the 14 services must be
  installed in `/etc/supervisor/conf.d/` in a privileged turn. Until then, 4 run
  under supervisord and 10 under the dual-mode script.

Closed in this round: stable `machine_id` in JSON/Parquet/SQLite, Qdrant gated
(no zero vector), deduplicated writers, Φ with `ceiling_hit`/`metric_id`/
precedence, backup+restore of DBs/Parquet lakes at boot.

Rule: absence becomes an implementation or an explicit `absent/degraded`; never
`operational` without a real source.

## 7. Boundaries between repositories

Maps: `docs/design/PSYCHOANALYTIC_NETWORK_MAP.md` (464D mesh) and
`docs/design/PSYCHOANALYTIC_SYSTEM_MAP.md` (total system: 4 planes, 40 lines, modules
outside the mesh and neuro/brain interfaces).

- `omnimind-native`: runtime, services, contracts, DBs, Parquet.
- `Doxihewu-OmniMind-Kernel`: engines/kernel and module; calculation reference.
- `omni_worker` / `omnimind-kilombo`: **code and operation reference**.
  They are not a runtime dependency of the native build; do not copy data/baselines
  from another machine.
- HF: query/restore upstream. The real public database is
  `omnimind-dodecatiad-v3-evidence`; `doxihewu-omnimind` is private and contains
  docs, not DBs.

## 8. Agent rules

Public engineering and contribution principles:

- Do not mix systems: the reference code (kilombo) serves to know what it does and
  how to convert it; not to bring Qdrant/DBs from another machine.
- Never declare `operational` without a real source; `degraded` with a reason is
  correct.
- Every absence must become an implementation or an explicit `not_localized`.
- Never commit/push without the operator's decision — see `CONTRIBUTING.md`.
- Treat the security policy in `SECURITY.md` and the contribution process in
  `CONTRIBUTING.md`; the documentation index and repository map are in
  `docs/README.md`.

## 9. Additional layers, security and public page

- **Bus & Phenomenology**: `crates/omnimind-bus` (SQLite WAL `bus.sqlite`),
  `crates/omnimind-phenomenology` (Poirazi–Koch dendritic qualia, Lacanian
  symbolic field, `MeaningMaker`, GWT ignition and `DreamObserver`), plus the
  scientific `dlport` port (`P1`–`P7`) and Dunker mediation
  (`crates/omnimind-affect/src/dunker.rs`).
- **Empirical IIT 4.0 (CPU-only)**: `scripts/iit4_mesh_offline.py`
  (`pyphi.estimate.estimate_substrate`, `substrate.complexes`, `phi_posterior`
  and cost telemetry).
- **Governance & Presentation**: [SECURITY.md](SECURITY.md),
  [CITATION.cff](CITATION.cff), [.github/FUNDING.yml](.github/FUNDING.yml) and
  the static page [docs/index.html](docs/index.html) (deployed via
  `.github/workflows/pages.yml` without heartbeat commits in history).