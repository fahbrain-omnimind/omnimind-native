# Changelog

All notable changes to OmniMind Native are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project is
released under [Apache-2.0](LICENSE).

## [Unreleased]

### Added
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