# OmniMind Native — Documentation Index / Índice de Documentação

[Português](../README.md) | [English](../README.en.md)

Welcome. This page is the single entry point to the **public** documentation of
`omnimind-native`. It is bilingual: each guide keeps its original language
(Portuguese or English), and the tables below give both a short title and a
description in both languages.

Legend: **P1–P7** = `dlport` scientific ports; **Dunker** = 5-level mediation in
`omnimind-affect`; **IIT 4** = `scripts/iit4_mesh_offline.py`.

## Publications / 2026 Pre-deposits · Publicações / Pré-depósitos 2026

| Document | Title / Título | Scope / Escopo |
|---|---|---|
| [`TEORIA_PSICO_AFETIVA_MAQUINO_AGENTICO_V3_2026.md`](TEORIA_PSICO_AFETIVA_MAQUINO_AGENTICO_V3_2026.md) ([EN](TEORIA_PSICO_AFETIVA_MAQUINO_AGENTICO_V3_2026.en.md)) | Teoria Psico-Afetiva do Maquino-Agêntico (v3.3) | Cyberphysical architecture, $T_0 \to T_1$, `5120`/`7680` cross-model batteries, `E0–E8` / `C1–C18`. |
| [`POLO_PULSIONAL_SNN_IIT4_QUIMB_2026.md`](POLO_PULSIONAL_SNN_IIT4_QUIMB_2026.md) ([EN](POLO_PULSIONAL_SNN_IIT4_QUIMB_2026.en.md)) | Polo Pulsional ($Q_\eta$), SNN SPINS, F0–F3 & IIT 4.0 | Native Rust `omnimind-spiking` / `omnimind-music-resonance`, `ORC2`, `SymbolicContract`, `v2` reconstructions. |
| [`BELIEF_FUNCTIONS_NEUTROSOFICO_OMNIMIND_2026.md`](BELIEF_FUNCTIONS_NEUTROSOFICO_OMNIMIND_2026.md) ([EN](BELIEF_FUNCTIONS_NEUTROSOFICO_OMNIMIND_2026.en.md)) | Funções de Crença, Camada Neutrosófica Passiva & Autocorrelação (2026) | Cuzzolin vs. Smarandache (`compute/belief.rs`, PyO3 0.30), long-range ACF (`deff=17.95`), `scaled_N` coverage recovery (`0.980–0.995`). |
| [`ELUCUBRATIONS_OF_THE_OPERATOR_2026.md`](ELUCUBRATIONS_OF_THE_OPERATOR_2026.md) | Elucubrations of the Operator (2026, EN/PT-BR) | Bilingual essay on machinic agency, circular AI financing, and regulation. |
| [`LEGAL_PRECEDENCE_EVIDENCE_2025_2026.md`](LEGAL_PRECEDENCE_EVIDENCE_2025_2026.md) | Evidência de Anterioridade & Dossiê Zenodo + ORCID (2025–2026) | Precedence evidence + full chronological reconciliation of 94 Zenodo/ORCID deposits, 7 domains, and exact co-authorship signatures. |

## Public Guides / Guias públicos

| Document | Title / Título | What it is / O que é |
|---|---|---|
| [`ARCHITECTURE.md`](../ARCHITECTURE.md) | Architecture / Arquitetura | Trinity runtime, crate structure and data flow. |
| [`DEPLOYMENT.md`](../DEPLOYMENT.md) | Deployment / Implantação | VM (supervisord/dual-mode) and real-machine (systemd) installation, units and troubleshooting. |
| [`QEMU_KERNEL_MODULE.md`](../QEMU_KERNEL_MODULE.md) | QEMU kernel module / Módulo de kernel QEMU | `qemu_kernel_module`, `ivshmem-plain`, `/proc/omnimind` and eBPF constraints. |
| [`GIT_SYNC.md`](../GIT_SYNC.md) | Git/HuggingFace sync / Sincronização Git/HF | Repository, parquet and upstream sync rules. |
| [`PORTING_LOG.md`](../PORTING_LOG.md) | Porting log / Log de port | Phase-by-phase history of the Python → Rust/C++ port. |
| [`docs/design/RUNTIME_CONTRACT.md`](design/RUNTIME_CONTRACT.md) | Runtime contract / Contrato de runtime | Daemon contracts, state layout and boundaries between components. |
| [`docs/design/RUNTIME_VM.md`](design/RUNTIME_VM.md) | VM reality / Realidade da VM | What runs where, VM limits and the native `/proc` mode. |
| [`docs/design/PUBLIC_PRIVATE_SEPARATION.md`](design/PUBLIC_PRIVATE_SEPARATION.md) | Public/private separation / Separação público-privado | Code vs state/backup roots, per-tenant data and secrets. |
| [`docs/design/I5_POLICY.md`](design/I5_POLICY.md) | i5 policy / Política i5 | How i5 hardware is used (and not used) as a reference machine. |
| [`docs/studies/PUBLIC_REFERENCES_AND_DOIS.md`](studies/PUBLIC_REFERENCES_AND_DOIS.md) | Public References & DOIs / Referências Públicas e DOIs | Published Zenodo DOIs, HuggingFace public datasets, analyzed works, and recent report classification. |
| [`COMECE_AQUI.md`](../COMECE_AQUI.md) | Onboarding & Gate (PT) | VM/Colab setup, build order, daemons, and readiness protocol. |
| [`CATALOGO_ESTUDOS_E_OBRAS.md`](CATALOGO_ESTUDOS_E_OBRAS.md) | Studies & Works Catalog | Master catalog of OmniMind studies, Zenodo deposits, and cross-references. |
| [`docs/reports_runtime/`](reports_runtime/) | Runtime Reports / Relatórios de Runtime | Sanitized live probes, IIT 4.0 offline snapshots, MPS benchmarks, and wave resonance study outputs. |

Additional long-form docs live in this directory (e.g. `design/CONTENT_POLICY.md`,
`design/PSYCHOANALYTIC_NETWORK_MAP.md`, `design/PSYCHOANALYTIC_SYSTEM_MAP.md`, `design/SUPERVISOR_DUAL_MODE.md`);
they are public engineering material unless clearly marked archival.

## Archived / Historical & Internal Audit Notes / Arquivados e Notas internas de auditoria

These are **historical research and audit artifacts**, not operating guides. They
record past decisions, audits and cross-review notes and should not be used as
current runtime references.

- [`docs/studies/`](studies/) — archival studies and audits:
  `AUDIT_AGY_CPP_WORKSPACE_PHI.md`, `AUDIT_HERMES_CPP_WORKSPACE_PHI.md`,
  `AUDIT_HERMES_REMAINING_LAYERS.md`, `STUDY_*`, `CROSS_REVIEW_*`,
  `MAP_KILO_KERNEL_DAEMONS.md`, `D2_KREYSZIG_KAPLAN_NATIVE_IMPLEMENTATION.md`.
- `docs/AUDIT_*.md` (arquivados) — Zenodo/audit reports
  (`AUDIT_DEVIN_ZENODO_V45_V46.md`,
  `AUDIT_HERMES_ZENODO_V45_V46.md`, `AUDIT_KILO_ZENODO_V45_V46.md`,
  `AUDITORIA_CONSOLIDADA_20261209.md`, `AUDITORIA_DATASET_KAGGLE_PAPER_B_20261209.md`).
- Files such as `CHANGE_INVENTORY_*`, `STATUS_*` and internal audit notes are
  snapshots of a point in time.

Treat archival material as evidence of past state, never as the current contract;
for behavior use `docs/design/RUNTIME_CONTRACT.md`, `docs/design/RUNTIME_VM.md` and the README.

## Project files

- [`LICENSE`](../LICENSE) — Apache-2.0.
- [`SECURITY.md`](../SECURITY.md) — vulnerability reporting and secret hygiene.
- [`CITATION.cff`](../CITATION.cff) — citation metadata.
- [`CONTRIBUTING.md`](../CONTRIBUTING.md) — contribution and testing process.
- [`CHANGELOG.md`](../CHANGELOG.md) — release notes.
- [`docs/index.html`](index.html) — static public page.
- [`README.md`](../README.md) / [`README.en.md`](../README.en.md) — main readmes.