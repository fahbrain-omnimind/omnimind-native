# Kilombo como padrão (i5 sovereign) — alinhamento com `omnimind-native`

Base: `/content/omnimind-kilombo-sovereign` (extraído de
`omnimind-kilombo-sovereign.tar.gz`, snapshot 2026-11-11, 129.601 entradas,
~1,2 GB descompactado, **sem `.git`**). O repositório live é GitLab; este
snapshot é a base para leitura/ports. O token/clone live está bloqueado neste
ambiente (ver abaixo).

## Inventário nativo (Kilombo)

- `src/kernel` — crates Rust:
  `ebpf_monitor` (common/ebpf/user), `entropic_memory`, `expectation_rs`,
  `freud10d`, `kernel_compute`, `langue`, `layered_transition/engine`,
  `memory_tier_guardian`, `metrics`, `nsh`, `somatic_daemon`,
  `sovereign_daemon`, `sovereign_kuramoto`.
- `src/kernel/sovereign_module` — C (`sovereign_module.c`), `.ko`, `Makefile`,
  `dkms.conf`, README (módulo de kernel/DKMS).
- `src/kernel/kernel_compute/cxx_workspace` — C++ (`shared_workspace_core`,
  pybind, `test_shared_workspace_parity.py`, pyproject/setup).
- `src/erika/affect_engine_c` — C/C++ (`olmoe_affect.c`,
  `omnimind_affect_patch.cpp`, headers, Makefile, bridges,
  `PATCH_INSTRUCOES.md`).
- `systemd/` — 11 units + timers (`ebpf-monitor`, `psi-maintainer`,
  `kernel-necromancy-compaction`, `asteroid-refresh`, `finance-scout`, etc.).
- `services/` — `somatic`, `disk-topology-scanner`, `mobile-monitor`,
  `predictive-cognitive-surface-materializer`, `chrome-repl`.
- `AGENTS.md`/`GEMINI.md` — branch `sovereign`, commits descritivos, **perguntar
  antes do push**, sanitizar `runtime_config`/`reports_runtime`, **sem
  `push --force`**, sem merge automático, veto do Artífice.

## Mapa para `omnimind-native`

| Kilombo | `omnimind-native` atual | Gap / próximo |
|---|---|---|
| `freud10d` | `consciousness`/`affect`/`iit` (parcial) | port/parity de freud10d e histerese |
| `kernel_compute` (affect/epsilon/neutro/temporal/phi/maat/scoring) | `kernel-core`, `affect`, `bayesian` | alinhar APIs/paridade e C++ workspace |
| `sovereign_kuramoto` | `integration-loop`/`kernel-core` (parcial) | portar lif/hopf/kuramoto e testes |
| `kernel_compute/cxx_workspace` | `workspace-core` (Rust) | referência C++/pybind; parity |
| `affect_engine_c` | `affect` (Rust) | referência C++/socket/bridge; integrar |
| `sovereign_daemon`/`somatic_daemon`/`memory_tier_guardian`/`metrics`/`nsh`/`langue`/`entropic_memory`/`expectation_rs`/`layered_transition` | `kernel-core`, `workspace-core`, `integration-loop`, `shadow` (parcial) | portar/facons por módulo, com golden tests |
| `sovereign_module` (.ko/DKMS) | `kernel_module/omnimind_ternary.c` (escopo diferente) | alinhar build/DKMS/testes; não confundir escopos |
| `systemd`/`services` | `deploy/systemd` | expandir para as units/services do Kilombo |

## Plano de port/integração

- **M0 — mapping/parity (read-only)**: comparar APIs/estado/testes Kilombo ×
  omnimind-native; congelar contratos; nenhum edit.
- **M1** — `freud10d`, `kernel_compute` (Rust + `cxx_workspace`), 
  `sovereign_kuramoto` com golden/parity.
- **M2** — `affect_engine_c` (C++) e `sovereign_module` (kernel/DKMS) com
  build/testes no host/QEMU; alinhar ao shim nativo atual.
- **M3** — `sovereign_daemon`/`somatic_daemon`/`memory_tier_guardian`/`metrics`/
  `nsh`/`langue`/`entropic_memory`/`expectation_rs`/`layered_transition` e
  systemd/services.
- **M4** — paridade/benchmark, sanitização e regras sovranas de git
  (branch `sovereign`, perguntar antes do push, sem force/auto-merge).

Status: mapping/inventário executado a partir do snapshot; **nenhuma mudança de
código ainda**. Clone live do GitLab bloqueado por `userdata`/token neste
ambiente (ver abaixo).

## Clone/token

`google.colab.userdata.get` falha aqui com
`AttributeError: 'NoneType' object has no attribute 'kernel'`; não achei
`GLAB_DEV_TOKEN` hardcoded no notebook. Para clonar o live, expor
`GLAB_DEV_TOKEN` + host/projeto no ambiente (ou clonar no Colab para
`/content/drive/MyDrive/...`, montado aqui). O snapshot já serve para M0/M1.