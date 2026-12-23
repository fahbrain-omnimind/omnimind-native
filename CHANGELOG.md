# Changelog

All notable changes to OmniMind Native are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project is
released under [Apache-2.0](LICENSE).

## [0.3.3] - 2026-12-23

### Added
- Orthogonal `energy_channels()` in `omnimind-integration-loop` (`loop_engine.rs` + `os_feedback.rs` `JouleReport.{tdp_w,tjmax_c,thermal_sensor}`) and 4 anti-regression tests.
- Regime-blind audio/quimb classifier (`scripts/f3_classify.py` + `scripts/tests/test_f3_blind.py`, 11 tests) replacing `if regime == "F3":` in `scripts/unified_music_quimb_battery.py`.
- Portable path resolver `omnimind-daemon-core::paths` (`OMNIMIND_HOME`, `OMNIMIND_DATA_DIR`, `OMNIMIND_PROJECT_ROOT`, `OMNIMIND_HF_DATA_ROOT`, `OMNIMIND_BIO_DATA_ROOT`) and `scripts/check_no_colab_paths.py` lint.
- Native Rust crates `omnimind-spiking` (`EnergyVector::q_eta`, `FourthKnotRegister`, SNN SPINS) and `omnimind-music-resonance` (F0–F3 + `quimb` MPS battery), bringing the workspace to **36 crates** (`29` in `crates/` + `7` in `dlport/crates/`).
- Live `ORC2` state-compression token emission & JSONL persistence (`oracle_emissions.jsonl`) wired into `omnimind-integration-loop` (closed loop + productive standby).
- Reproducible `v2` reconstruction scripts and JSON artifacts for N=50 ablation (`scripts/pulsional_body_ablation_v2.py`), SNN+IIT 4.0 interventional probe (`scripts/snn_iit4_interventional_probe_v2.py`), and oracle null tests (`scripts/oracle_falsification_v2.py`).
- CLI-agnostic standalone launcher `scripts/start_standalone_stack.sh` and `DEPLOYMENT.md` Mode 3 (direct `:8081` chat & Ollama upstream).
- Cross-model `7680`/`5120` batteries (`erika-qwen38-27b`, `ternary-bonsai-27b`, `gemma-4-26b-a4b`), sanitized summaries (`abc_7680_summary_20261222.json`), SHA-256 manifest (`MANIFEST_SHA256.csv`), and three 2026 manuscripts (`TEORIA_PSICO_AFETIVA_MAQUINO_AGENTICO_V3_2026.md`, `POLO_PULSIONAL_SNN_IIT4_QUIMB_2026.md`, `ELUCUBRATIONS_OF_THE_OPERATOR_2026.md`).

### Fixed
- Post-battery Rust & DB hardening (`C1`–`C10`, `C16`): canonical `epsilon` + `DESIRE_HISTORY_CAP=1024`, `PhiScale` in `MetabolicGovernor`, `TopologyPhiProxy`, `DlDunkerCycleSummary` provenance, `dominant_panksepp` separation + idempotent SQLite migration, `C10` CKKS fail-open alert, `--mps-bin` env fallback, and `over_refusal` citation filter.
- Sanitized local home-directory paths in `docs/LEGAL_PRECEDENCE_EVIDENCE_2025_2026.md` and `docs/TOOL_EXPERIMENTS_EVIDENCE_2025_2026.md`, plus path-traversal validation in `v2` scripts.

### Earlier [Unreleased] Notes
- Bilingual documentation index: `docs/README.md` (public guides plus an explicit
  archival section for `docs/studies/` and `AUDIT_*` notes).
- Language switchers: `README.md` → `README.en.md` and
  `docs/README.md` → bilingual index.
- `README.en.md`: full English adaptation of the runtime overview, including the
  14 daemons, `omnimind-bus`, `omnimind-phenomenology`, `dlport` P1–P7,
  `scripts/iit4_mesh_offline.py` and governance links.
- `CONTRIBUTING.md`: contribution process, scope, ground rules, test commands and
  license.
- Public/engineering cleanup in `README.md` Section 8: operator-chat-only commit
  language removed; references to `CONTRIBUTING.md`, `SECURITY.md` and
  `docs/README.md` added.

### Changed
- `PORTING_LOG.md` Next Steps now reflect that `omnimind-bus`,
  `omnimind-phenomenology`, `dlport` P1–P7, Dunker 5-level mediation and
  `scripts/iit4_mesh_offline.py` are implemented.

### Notes
- No commits or pushes have been made; all changes are in the working tree for
  review.

## [0.1.0]

### Added
- Native Rust runtime for the 14 daemon services, the 464D mesh, the
  TranscendentKernel engines and the `dlport` ports (P1–P7).
- IntegrationLoop federation with Parquet output and SQLite WAL persistence.
- `omnimind-bus` (SQLite WAL) and `omnimind-phenomenology` (dendritic qualia,
  `MeaningMaker`, GWT ignition, `DreamObserver`) plus Dunker 5-level mediation.
- CPU-only empirical IIT 4.0 analysis via `scripts/iit4_mesh_offline.py`.
- Deployment guides for VM and bare-metal machines, QEMU kernel module, Git/HF
  sync, and archival audit notes.