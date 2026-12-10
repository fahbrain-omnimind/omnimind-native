# Porting matrix — 2026-12-10

Status: mapping/contracts. No incremental daemon port code has been started yet.
Source of truth: `/content/omnimind-native` (native root). The old
`omnimind-native/` copy inside the live repo is archived and must not be used as
a reference.

## Source of truth / old copy

- Native root: `/content/omnimind-native` — current crates, M1c, batteries,
  Cargo.lock, deploy templates, docs.
- Old copy: `/content/omnimind-kilombo-sovereign-live/omnimind-native` — older
  snapshot (no M1c, no batteries, no Cargo.lock); diff reported ~147 files /
  251 diff entries. It is tracked in the live repo but is obsolete; archived to
  `/content/archive/omnimind-native-legacy-20261210` and removed from the live
  tree in this pass. Any old scripts/docs pointing at the copy should be redirected
  to the native root.
- `PORTING_LOG.md` section 1.4 was stale (it treated `omnimind-sovereign-daemon`
  and `omnimind-py` as native crates/files). Fixed as docs; no code changed.

## Reality check / Python-first (2026-12-10)

The live system’s core is Python/shell: `src/` has 2,471 files / 612,029 lines
and `scripts/` has 7,301 files / 1,446,291 lines, including 6,636 `.py` and
2,144 `.sh`. The native root is a Rust/C++ target with selected native ports.
The claim that “the important code is Rust” is misleading for the live i5
system; Rust is a selective port for hot/control/proc/DKMS/machine-ternary
paths, not the bulk. The matrix’s actual paths/LOC are authoritative.

`src/` and `scripts/` are the system; all their modules are in scope. The
`DIRECTORY_CONTRACT.yaml` markers (deprecated, historical_stub_or_shim, stub,
shim, redirect, superseded, compatibility, legacy, _recuperado/_recuperada,
non_python_or_empty, autopoietic_repair) and 1,207 marker files mark the mixed
surface. Policy: Python-first/reference/parity for active/integration modules;
archive/redirect/verify for deprecated/stub/shim/redirect/superseded/legacy;
contract/fixture for pending; patch ledger/fixtures for remendos/autopoietic
repairs. No block port; no removal of remendos before parity; Rust only where it
pays. Full inventory: `docs/PYTHON_INVENTORY_2026-12-10.md` and
`scripts/python_inventory.py`.

## Daemons / small contracts

Reported LOC in this message vs actual live files are listed separately; the
actual values are authoritative for this mapping. The discrepancy means the
reported numbers may come from another version/copy and should be confirmed.

| Item | Actual path / LOC | Reported | Status / impact | Action |
|---|---|---|---|---|
| `sovereign_daemon` | `scripts/sovereign/sovereign_daemon.py` 4332; `sovereign_daemon_54.py` 3539 | 2485; `state_builder` ~1050 | No native crate. IPC, state_builder, storage, sensors, ontology, cmd. High impact if control plane; high difficulty for body, medium for contract. | Map IPC/state/procfs and port incrementally. First: contract/spec for IPC frames, state_builder inputs/outputs, procfs sensors, storage transactions; then small ports with parity tests. No code port yet. |
| `somatic_daemon` | `src/embodied_cognition/somatic_daemon.py` 329 | 1354 | Operational; medium/low. | Study; port only if bare-metal/VM use appears. |
| `memory_tier_guardian` | `scripts/system/memory_tier_guardian.py` 500 | 583 | Operational; medium/low. | Study; port only with a concrete bare-metal/VM consumer. |
| `langue` | `src/kernel_voice/langue_kernel_interface.py` 562; `src/security/langue_phagocyte.py` 268 | 917 | Small, but privileged (`chmod`/`chattr`); no block port. | Map contracts; decide by consumption; do not port as a block. |
| `nsh` | `src/kernel/nsh/` Rust crate (`Cargo.toml`, `src/lib.rs`, `test_nsh.py`); mmap-dependent | 132 | Already a crate in the live tree; small. | Map contract/consumption; it is not a block; decide whether to promote to native root. |
| `entropic_memory` | `src/infrastructure/dream_weaver_entropic_memory.py` 764 | 239 | Small/operational. | Map contract; decide by consumption. |
| `expectation_rs` | `crates/omnimind-integration-loop/src/kuramoto/expectation_net.rs` | 162 | Small; already in native crate. | Map contract; no block port. |
| `metrics` | `src/consciousness/metrics.py` 395 | 199 | Small/operational. | Map contract; decide by consumption. |
| `cxx_workspace` | C++/pybind reference/fixtures, no C++ in native | — | API contract, not parallel implementation. | Use as reference/fixtures; keep pybind as contract only. |
| `affect_engine_c` | `src/erika/affect_engine_c/` (`olmoe_affect.c`, patch/headers/bridges/Makefile) | — | OLMoE motor in C; do not port; 132D injection. | Standardize AF_UNIX 132D contract and bridges; keep motor in C; parameterize Makefile paths; no native client. |

### `sovereign_daemon` mapping first slice

- IPC: UNIX socket protocol/frame boundaries, request/response/state queries,
  authorization/errors, connection lifecycle.
- State: `state_builder` inputs/outputs, persistence/atomicity, snapshots,
  consistency with storage/ontology.
- procfs: sensor/process sources, sampling, permissions, failure modes.
- Storage/sensors/ontology/cmd: ownership, idempotency, rollback, logs.
- Port order: contract → read-only observer/parity → one command/state operation
  → full governor. Difficulty body high; contract medium.

## systemd / services

- Native `deploy/systemd`: 5 units (backup supervisor, Erika, gemelo daemon, timers).
- Live: `scripts/systemd` 33, `scripts/services` 277, `systemd/units` 20,
  `config/systemd` 20. The 35 hardcoded-path units use `/home/fahbrain`,
  `User/Group=fahbrain`, `.venv` and `PYTHONPATH`; `/mnt/offload` and
  `/content/hf_data` do not occur in any live unit (checked).
- Action: parameterized templates/`EnvironmentFile`/systemd specifiers, not
  literals. The template/README is in `deploy/systemd/`; the 35-unit inventory
  is `deploy/systemd/MAPPING_35.md` and the generator is
  `scripts/parameterize_systemd.py` (native root). Applying the 35 live units is
  the next increment. Operational units were not rewritten blindly.

## Affect mesh / AF_UNIX 132D

- `src/erika/affect_engine_c/` contains the OLMoE C motor, headers, bridges and
  Makefile. The packet is 132 floats (104 dodeca + 28 affect) + timestamp +
  padding, AF_UNIX SOCK_DGRAM; the bridges use 576-byte frames.
- Contract: `src/erika/affect_engine_c/AF_UNIX_132D_CONTRACT.md`; Makefile paths
  are parameterized (`AFFECT_SNAP`, `AFFECT_VENV`, `AFFECT_SOCK`). The motor stays
  C; no native client; no parallel C++ implementation.
- The final sentence in the request ("essa malha enbtr") arrived truncated; this
  matrix includes the affect mesh. If there was an additional condition, please
  complete it.

## Verification

- Docs/manifest changes: `python -m json.tool` for JSON; `bash -n` for shell;
  `make -n` for Makefile; no OLMoE model run.
- `PORTING_LOG.md`/matrix are docs; no native crate/CI gate changed.
- Archive/copy and live systemd/affect contract commits are separate from native
  code; the native root remains the source.