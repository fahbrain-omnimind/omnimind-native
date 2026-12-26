# OmniMind Native — VM runtime and real-machine runtime

[Português](README.md) | [English](README.en.md) · [Live Page (.io)](https://fahbrain-omnimind.github.io/omnimind-native/) · [ORCID](https://orcid.org/0009-0002-0911-5464) · [Cite (`CITATION.cff`)](CITATION.cff) · `Apache-2.0` License

This repository is the **native runtime** of OmniMind. The “model” is not the
LLM: it is the system — the psychodynamic state, the kernel, the non-binary
machine and the network. The LLM/GGUF is interface/action, not the core.

### In 30 seconds

- **Hypothesis:** coupling a native homeostatic runtime (14 Rust daemons, 464D mesh, federated Dodecatiad V2, pulsional pole $Q_\eta$) with LLM internal-activation spectroscopy ($T_0 \to T_1$ via `cb_eval`/`mps.bin`) enables measuring and governing operational boundaries without anthropomorphizing human consciousness.
- **Verified in code/experiments:** 36 Rust crates (`cargo test`), Phase 3 admissibility over empirical TPM, orthogonalized `energy_channels()`, `v3_clean` battery across 5 models (`7680` tokens, $T=0$), L4 `v2` replication (`rep1`/`rep2` + `Muse-Glimmer-1.5-30B`), and sanitized Parquet release pack in [`docs/reports_runtime/release_pack_20261224/`](docs/reports_runtime/release_pack_20261224/).
- **Open scope & negative/falsifiable results:** `H0_ceremonial` and `H0_granger` did not reject the null in the `quimb` probe; `N=12` in PyPhi 2.0 still exceeds the session window even without OOM (`cache_repertoires=False`); and no runtime metric claims human phenomenal consciousness.

**Minimal glossary:** **Dodecatiad V2** (federated 12-house system state vector) · **464D Mesh** (368 clinical + 96 regulatory dimensions under INRC algebra) · **OMNIHOT1** (shared-memory frame in `/dev/shm`) · **Phase 3 Admissibility** (local TPM transition pruning) · **Pulsional Pole ($Q_\eta$)** (normalized endogenous pressure from power, thermal, memory, and nociception) · **Erika (`cb_eval`)** (`:8081` proxy server + hidden tensor capture `mps.bin` on `:8098`).

### Evidence & Reproducibility Map

| Claim / Axis | Script / Crate | Public Artifact | Main Result |
|---|---|---|---|
| $Q_\eta$ orthogonality & 4th link | `crates/omnimind-spiking/`, `scripts/pulsional_body_ablation_v2.py` | [`exp2_fourth_knot_stress_20261223.json`](docs/reports_runtime/exp2_fourth_knot_stress_20261223.json) | `16/16` tests; violations `35.9 → 2.26` under non-stationary stress |
| `v3_clean` battery (5 models, `7680`) | `scripts/signifier_homeostasis_battery.py` | [`v3_clean_signifier_items.parquet`](docs/reports_runtime/release_pack_20261224/v3_clean_signifier_items.parquet) | `150` items (`30/30` Gemma/Magistral, `29/30` DeepSeek, `28/30` Muse, `27/30` Nemotron) |
| L4 `v2` battery (`DIVA`/`DIAG`/`CODING`) | `scripts/{diva,diag,coding}_*.py` | [`l4_diva_summary.parquet`](docs/reports_runtime/release_pack_20261224/l4_diva_summary.parquet) | `40` DIVA rows, `32` DIAG, `8` CODING (`0` nulls in `chi_eff_mean`) |
| SNN interventional probe (`IIT 4.0`) | `scripts/snn_iit4_interventional_probe_v2.py` | [`snn_iit4_interventional_probe_v2_20261222.json`](docs/reports_runtime/audits_20261221_22/snn_iit4_interventional_probe_v2_20261222.json) | Adapter dependence; `habituated` $\varphi_s = 0.011927\text{ ibits}$ |
| Oracle falsification + `ORC2` | `crates/omnimind-kernel-core/src/ceremonial_oracle.rs` | [`oracle_falsification_v2_20261222.json`](docs/reports_runtime/audits_20261221_22/oracle_falsification_v2_20261222.json) | `H0_ceremonial` & `H0_granger` not rejected; DB-free readable `ORC2` |

This repository prepares the same software for installation on the user's real
machine (systemd/supervisord/script); the VM is the development and operational
validation environment. Full operational guides: [COMECE_AQUI.md](COMECE_AQUI.md) and [DEPLOYMENT.md](DEPLOYMENT.md).

## Publications / 2026 Pre-deposits

- [Psycho-Affective Theory of the Machinic-Agentic (v3.3, EN)](docs/TEORIA_PSICO_AFETIVA_MAQUINO_AGENTICO_V3_2026.en.md) ([PT](docs/TEORIA_PSICO_AFETIVA_MAQUINO_AGENTICO_V3_2026.md)) — Cyberphysical architecture, $T_0 \to T_1$ spectroscopy, `5120`/`7680` batteries, and falsification criteria.
- [Pulsional Pole ($Q_\eta$), SNN SPINS, F0–F3 Musical Resonance, and IIT 4.0 / `quimb` (EN)](docs/POLO_PULSIONAL_SNN_IIT4_QUIMB_2026.en.md) ([PT](docs/POLO_PULSIONAL_SNN_IIT4_QUIMB_2026.md)) — Native Rust ports (`omnimind-spiking`, `omnimind-music-resonance`), `ORC2`, `SymbolicContract`, and `v2` reconstructions.
- [Belief Functions, Passive Neutrosophic Layer, and Epistemic Calibration Under Long-Range Autocorrelation (EN)](docs/BELIEF_FUNCTIONS_NEUTROSOFICO_OMNIMIND_2026.en.md) ([PT](docs/BELIEF_FUNCTIONS_NEUTROSOFICO_OMNIMIND_2026.md)) — Ontological separation `BinaryBpa` vs. `NeutrosophicTripletPassive` (`compute/belief.rs`, 10 PyO3 0.30 bindings) and long-memory coverage recovery (`v1`/`v2`/`v2.1`).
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

- **Canonical `.tar.gz` backup (Private Hugging Face — up to 10 GiB):** after VM restore or during continuous operation, use `scripts/omnimind_hf_backup.py` (`--restore`, `--backup`, `--loop --interval-seconds 1800`, `--list`) to retain the last 2–3 verified backups (`PRAGMA integrity_check` + SHA-256) in the private dataset configured in `OMNIMIND_HF_BACKUP_REPO`.
- **Continuous backup on VM/Colab (`--loop` required):** in containers without `systemd` PID 1, `omnimind-backup-supervisor.timer` **does not fire**; run `scripts/omnimind_backup_supervisor.py --config <private.json> --loop` in the background (`0600` config outside the repo). For GDrive **shared shortcuts**, use the symlink-free path under `/content/drive/.shortcut-targets-by-id/<ID>/...`. `omnimind-integration-loop-service` batches Parquet writes (`OMNIMIND_PARQUET_BATCH_SIZE=500` / `60 s`).
- **Default analysis and coupling flags (enabled by default):** `OMNIMIND_COUPLE_SPIKING_BOUNDED=1` (bounded coupling `spiking_shadow`/`music_f3_shadow` in `integration-loop`), `OMNI_INTERSUBJECTIVE_THINK=1` (intersubjective framing injection in `erika_server`), and `ERIKA_PREFILL_GATE=1` (T0 spectral gate via `cb_eval` `mps.bin`). Pass `=0` to disable explicitly in ablations.

## 4. System flow (36 Rust crates · 14 daemons)

```mermaid
flowchart LR
  S["Sensors (/proc, L4, cgroups)"] --> D["Dodecatiad 12 Houses + Freud 10D"]
  D --> W["SharedWorkspace (OMNIHOT1) & SQLite WAL Bus"]
  W --> M["14 Daemons + 464D Mesh (INRC) + Phenomenology"]
  M --> A["Phase 3 Admissibility (Dunker + dlport P1–P7)"]
  A --> E["Erika (:8081) ↔ llama-server cb_eval (:8098)"]
  E -->|"χ_eff, u_target, ξ, subject_process"| W
```

**Map of the 36 crates (`29` workspace + `7` `dlport/`):**
- **Daemons & Bus (15):** `omnimind-integration-loop`, `omnimind-workspace-core`, `omnimind-kernel-core`, `omnimind-bus`, `omnimind-daemon-core`, `omnimind-service-cli`, `omnimind-snapshot`, `omnimind-shm`, `omnimind-shadow`, `omnimind-ternary`, `omnimind-septenary`, `omnimind-bayesian`, `omnimind-vector`, `omnimind-telemetry`, `omnimind-ipc`.
- **Mesh, Phenomenology, Pulsional & Admissibility (13):** `omnimind-mesh`, `omnimind-phenomenology`, `omnimind-consciousness`, `omnimind-iit`, `omnimind-affect`, `omnimind-admissibility`, `omnimind-negentropy`, `omnimind-refusal`, `omnimind-cn-bridge`, `omnimind-cn-ledger`, `omnimind-qbf-live`, `omnimind-spiking`, `omnimind-music-resonance`.
- **Bindings & Scientific Port (8):** `omnimind-py` + `dlport/crates/omnimind-dl-{core,fit,stats,dyn,bo,pde,mcda}` (`P1`–`P7`), plus `qemu_kernel_module` and 3 MCP servers (`mcp/`).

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
- **OmniMind system**: `/content/venvs/omnimind` (`scripts/omnimind_python_env.sh`), with `requirements.txt` (FastAPI, uvicorn, httpx, duckdb, pyarrow, pandas, numpy, huggingface_hub, `mcp<2`, `gguf`, `maturin`, `pymupdf`, `pytesseract`) + PyO3 `omnimind_native` wheel built from `crates/omnimind-py` (`VIRTUAL_ENV=/content/venvs/omnimind maturin develop --release`).
- **PyPhi 2.0 / IIT 4.0**: `/content/venvs/pyphi` (Python 3.13+, `requirements-iit4.txt`, PyPhi `2.0.0rc5.dev74+ga01f8e9e`, no legacy `collections` shim).
- **Readiness Gate (mandatory post-boot protocol):** before starting any experiment, verify: (1) `cargo test --workspace --exclude omnimind-py`, (2) `pytest -q tests/` (including `test_omnimind_native.py` and MCPs), (3) `14/14` daemons `operational` + `:8081/health` `ok`. If any check fails, remain in diagnostic mode.
- Rust services do not use Python; the control plane/knowledge/backup use the
  system venv, never Hermes's.

## 6. Implementation status (do not confuse with “ready”)

Implemented and verified:
- **464D mesh in Rust**: `omnimind-mesh` crate (15 sub-networks, INRC,
  464↔64 projections, SQLite+Parquet, 65 tests).
- **Parquet output** of the Dodecatíade federation: one partition per cycle,
  versioned schema, round-trip (`150` tests in `integration-loop`: `90` lib + `60` integration).
- **Dodecatíade ingestion into SharedWorkspace**: 12 houses as `dodeca.*`
  modules, OMNIHOT1 frame with 14 modules, DB and metrics (56 tests).
- **Liveness doctor** and supervisor without systemd.

Still missing or under correction (P0):
- **104D**: documentation only; no module/DB/endpoint (`state_104d=not_localized`).
- **Real kernel space (`/proc/omnimind`, `.ko`, eBPF)**: does not run in the
  container. In the VM the **proc function** is provided by the native `/proc`
  (`mode=vm_native_proc`, process count, load, memory, cgroups), and this does
  **not degrade** the runtime; for real kernel space use QEMU TCG guest or the
  user's real machine. See `docs/design/VM_REALITY_QEMU.md`.
- **Public/private separation and multi-tenancy**: code in the repo; DBs, Parquet,
  backups and secrets live in the state root/backup root per tenant. See
  `docs/design/PUBLIC_PRIVATE_SEPARATION.md`.
- **Supervisor**: `supervisord` installed; the 14-service config can be installed
  in `/etc/supervisor/conf.d/` or run via `scripts/start_standalone_stack.sh`
  (14/14 services operational).

Closed: stable `machine_id` in JSON/Parquet/SQLite, Qdrant gated (no zero
vector), deduplicated writers, Φ with `ceiling_hit`/`metric_id`/precedence,
backup+restore of DBs/Parquet lakes at boot, terminal/Erika content policy
(`server/content_policy.py` + `config/content_policy.json`), sensitive-module /
tutelage gate (`server/sensitive_modules.py` + `config/sensitive_modules.json`,
opt-in off by default requiring explicit consent), and host-native TDP/Tjmax
detection (`powercap`/`thermal` sysfs or vCPU-neutral estimate on VMs, no
hardcoded i5 `unwrap_or(45.0)`).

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
- HF: query/restore upstream. The public reference dataset is
  `omnimind-dodecatiad-v3-evidence` (no runtime dependencies on private repositories).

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