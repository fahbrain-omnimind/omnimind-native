# Kilombo como padrão (i5 sovereign) — alinhamento com `omnimind-native`

Base: `/content/omnimind-kilombo-sovereign` (extraído de
`omnimind-kilombo-sovereign.tar.gz`, snapshot 2026-11-11, 129.601 entradas,
~1,2 GB descompactado, **sem `.git`**). O repositório live é GitLab; este
snapshot é a base para leitura/ports. O token/clone live está bloqueado neste
ambiente (ver abaixo).

### Instâncias/integridade

Três snapshots, nenhum com `.git`:

- MyDrive main: 307.529.777 B (Nov 11), sha256 `5395fa2f…` (não é o do `.sha256`).
- `omnimind_backup`: 223.040.761 B (copia Dec 6), sha256 `cc05db6e…` =
  `omnimind-kilombo-sovereign.sha256` (**verificado**).
- historical `20261025`: 301.766.156 B (Oct 25).

O backup verificado é subconjunto (26.800 arquivos vs 128.571 do main), mas
`AGENTS.md`, `freud10d/src/lib.rs` e `sovereign_kuramoto/src/lib.rs` têm hashes
idênticos. Extraído também em `/content/omnimind-kilombo-sovereign-verified`.
Use o main para a superfície completa e o backup para base certificada; não
afirme que o main é certificado por aquele `.sha256`.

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
| `freud10d` | **já portado**: `omnimind-kernel-core/src/freud10d.rs` (constantes, apparatus, forward, neutrosophic, build_perception) | parity/behavior vs Kilombo pyo3/ndarray |
| `kernel_compute` (affect/epsilon/neutro/temporal/phi/maat/scoring) | **já portado**: `omnimind-py/src/kernel_compute.rs`, `kernel-core`/`affect`/`bayesian` | alinhar APIs/paridade e C++ workspace |
| `sovereign_kuramoto` (lib/kuramoto/lif/hopf) | **já portado**: `omnimind-integration-loop/src/kuramoto.rs` + `omnimind-py/src/kernel_kuramoto.rs` | parity/step/run/order params |
| `kernel_compute/cxx_workspace` | `workspace-core` (Rust) | referência C++/pybind; parity/faltas |
| `affect_engine_c` | `affect` (Rust) + `integration-loop/src/compute/affect.rs` | referência C++/socket/bridge; integrar |
| `sovereign_daemon`/`somatic_daemon`/`memory_tier_guardian`/`metrics`/`nsh`/`langue`/`entropic_memory`/`expectation_rs`/`layered_transition` | `kernel-core`, `workspace-core`, `integration-loop`, `shadow` (parcial) | portar/facons por módulo, com golden tests |
| `sovereign_module` (.ko/DKMS) | `kernel_module/omnimind_ternary.c` (escopo diferente) | alinhar build/DKMS/testes; não confundir escopos |
| `systemd`/`services` | `deploy/systemd` | expandir para as units/services do Kilombo |

## Plano de port/integração

- **M0 — mapping/parity (read-only)**: comparar APIs/estado/testes Kilombo ×
  omnimind-native; **freud10d, kernel_compute, kuramoto, workspace e affect já
  têm port/nome nos crates nativos**, então M0 é paridade/contrato, não
  re-port. Congelar fixtures; nenhum edit.
- **M1** — prioridade: `cxx_workspace` (C++/pybind) e `affect_engine_c`
  (C++/socket/bridge), `sovereign_module` (.ko/DKMS), systemd/services; além
  de parity de freud10d/kuramoto/kernel_compute.
- **M2** — daemons/módulos restantes (`sovereign_daemon`, `somatic_daemon`,
  `memory_tier_guardian`, `metrics`, `nsh`, `langue`, `entropic_memory`,
  `expectation_rs`, `layered_transition`) com facões/golden tests.
- **M3** — integração ao supervisor/LLM/hoost, systemd/services, paridade/
  benchmark, sanitização e regras sovranas de git (branch `sovereign`,
  perguntar antes do push, sem force/auto-merge).

Status: mapping/inventário executado a partir do snapshot; **nenhuma mudança de
código ainda**. Clone live do GitLab bloqueado por `userdata`/token neste
ambiente (ver abaixo).

## Clone/token

`google.colab.userdata.get` falha aqui com
`AttributeError: 'NoneType' object has no attribute 'kernel'`; não achei
`GLAB_DEV_TOKEN` hardcoded no notebook. Para clonar o live, expor
`GLAB_DEV_TOKEN` + host/projeto no ambiente (ou clonar no Colab para
`/content/drive/MyDrive/...`, montado aqui). O snapshot já serve para M0/M1.