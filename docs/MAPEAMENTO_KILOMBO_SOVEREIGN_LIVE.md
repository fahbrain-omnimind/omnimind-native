# Mapeamento: Kilombo sovereign live (`ebe4c1f5`) × `omnimind-native`

> **STATUS:** BASE / RASCUNHO — não finalizado; repo privado; sujeito a avaliação.

> Documento de mapeamento/arquitetura, gerado em leitura-only. Não altera código, não faz
> commit e não expõe segredos. Fontes: `/content/omnimind-kilombo-sovereign-live`
> (HEAD `ebe4c1f5`, 2026-12-10) e `/content/omnimind-native` (working tree, 14 crates).
> O subdiretório `omnimind-native/` **dentro** do live é uma cópia diferente e não é a
> referência — o nativo é a raiz `/content/omnimind-native`.

## 1. Resumo executivo do estado live

### 1.1 Identidade e tamanho

| Item | Valor observado |
|---|---|
| Caminho | `/content/omnimind-kilombo-sovereign-live` |
| HEAD | `ebe4c1f5811fe5104dec771e16e03c51fc561d68` — "Kilombo sync: sanitized runtime artifacts — 2026-12-10T03:06:18Z" (2026-12-10 00:06:22 -0300) |
| Histórico | 1 commit (`git rev-list --count HEAD` = 1): não há diff por commit (`HEAD~n`) nem história para auditar |
| Arquivos rastreados | 27.331 (`git ls-files`) |
| Working tree | ~1,0 GB (`du -sh .` = 1007M), incluindo `.git` 207M, `docs/` 492M, `runtime_config/` 113M, `scripts/` 84M, `revisao/` 51M, `src/` 36M, `tests/` 6,9M e `omnimind-native/` 15M |
| `VERSION` | 2.0.0 |
| `docs/` | 714 entradas no diretório; 12.998 arquivos rastreados (492 MB) |
| `src/` | 2.462 arquivos (36 MB); `src/erika` 51, `src/kernel` 127, `src/consciousness` 287 |
| `systemd/` | 35 arquivos rastreados (20 em `systemd/units/` + 15 na raiz) |
| `services/` | 9 arquivos (6 units/timers + `chrome-repl/` com 3 arquivos Node) |

Distribuição por top nível (arquivos rastreados): `docs/` 12.998, `scripts/` 7.345,
`src/` 2.462, `runtime_config/` 2.367, `revisao/` 879, `tests/` 798,
`omnimind-native/` 171, `config/` 78, `.codex/` 63, `systemd/` 35,
`tests.old/` 25, `data/` 18, `apps/` 15, `knowledge_base/` 12, `web/` 9,
`services/` 9, `notebooks_kaggle_edit/` 5, `VERSION` 1.

Dentro de `src/`, os subdir dominantes são: `consciousness` 287, `autopoietic` 199,
`integrations` 137, `kernel` 127, `security` 125, `quantum` 100, `infrastructure` 98,
`sovereign_subject` 71, `cognitive` 66, e 51 cada para `memory`, `erika`, `core`.

Código nativo relevante em `src/kernel` (locais aproximados, somando `.rs/.c/.cpp/.hpp/.h/.py`):

| Módulo | Arquivos | LOC |
|---|---|---|
| `sovereign_daemon` | 7 | 2.485 (`state_builder` 1.050, `cmd` 482, `main` 284, `sensors` 213, `ontology` 180, `storage` 172, `ipc` 104) |
| `ebpf_monitor` | 4 | 1.417 (BPF + userspace) |
| `somatic_daemon` | 1 | 1.354 (binário Rust, SQLite/ctrlc) |
| `kernel_compute` | 19 (inclui `cxx_workspace` e testes) | 3.361 (Rust 2.506 em 12 arquivos; C++ 223; testes/parity) |
| `sovereign_module` | 2 | ~1.791 (inclui `.ko/.mod/.cmd` de build; `sovereign_module.c` 60 KB) |
| `langue` | 5 | 917 (cdylib pyo3; memmap2/rusqlite/sha2, `chmod/chattr`) |
| `layered_transition` | 2 | 751 (engine + teste Python) |
| `memory_tier_guardian` | 1 | 583 (binário standalone) |
| `entropic_memory` | 1 | 239 |
| `metrics` | 3 | 199 |
| `expectation_rs` | 1 | 162 |
| `nsh` | 2 | 132 |
| `sovereign_kuramoto` | 5 | 1.224 (`kuramoto` 435, `lib` 385, `hopf` 220, `lif` 184 + `__init__.py`) |
| `freud10d` | 1 | 368 (cdylib/rlib; pyo3 0.20, ndarray 0.15, serde) |
| `_archived_legacy_so_20261121` | 1 | 85 (legado arquivado) |

`src/kernel/kernel_compute/cxx_workspace`: `shared_workspace_core.cpp` 175, `pybind_workspace.cpp` 48,
`module_state.hpp`, `setup.py`/`pyproject.toml`, `test_shared_workspace_parity.py`, `egg-info`.
`src/erika/affect_engine_c`: `olmoe_affect.c` 784, `olmoe_base.c` 397, `omnimind_affect_patch.cpp`,
headers (`st.h`, `json.h`, `tok.h`, `tok_unicode.h`, `compat.h`, `affect_inject.h`), `Makefile`,
bridges Python (`affect_socket_client.py`, `omnimind_affect_bridge.py`, `affect_proxy.py`,
`olmoe_affect_chat.py`) e `PATCH_INSTRUCOES.md` — 1.181 LOC C/C++.

`services/` é majoritariamente Python/systemd (`omnimind-somatic`, `mobile-monitor`,
`disk-topology-scanner` + timer, `predictive-cognitive-surface-materializer` + timer) e um
repl Node (`chrome-repl/index.js`).

### 1.2 O que o live é — e o que não é

- É um **mirror sanitizado/índice de um sistema federativo**, dominado por documentação,
  scripts e artefatos de runtime: 12.998 docs + 7.345 scripts + 2.367 `runtime_config`
  versus 2.462 arquivos em `src/`. Não é um repositório "código primeiro".
- O código executável relevante está em `src/kernel` (Rust/C/C++), `src/erika` (Python + motor
  C de afeto), `systemd/`/`services/` (unit files) e `scripts/` (orquestração).
- **Não é cópia do nativo.** É o lado "live/i5" (operação, modelos, auditoria, scripts).
  O nativo é o port Rust/C++ com fixtures/golden e surface PyO3.
- A cópia `omnimind-native/` dentro do live (171 arquivos, 11 crates) é **anterior** ao nativo
  atual: não tem `Cargo.lock`, `config/`/`configs/`, docs de parity
  (`PARITY_DIVERGENCES.md`, `PYTHON_NATIVE_PORT.md`, `STATUS_2026-12-10.md`), não tem
  `crates/omnimind-py/src/kernel_freud10d.rs` e não tem as 3 `pyfunction` neutrosophic_* do
  M1c; 147 arquivos diferem do nativo atual. Serve só para diff histórico, não como referência.

### 1.3 Diferenças vs snapshot (com limitação explícita)

- Snapshot de referência antigo (descrito em `docs/KILOMBO_STANDARD_ALIGNMENT.md`): commit
  `c61f3fe...`, tarball de 225.939.743 B / 128.572 arquivos, **sem `.git`**. Neste ambiente
  esse diretório/tarball **não está presente**, portanto não foi possível fazer diff direto
  (nenhum `diff -r` contra o snapshot).
- O live tem `.git` (207 MB) e **um único commit**; o snapshot antigo não tinha `.git`.
- O commit atual é explicitamente de **sanitização de artefatos de runtime**
  (`runtime_config/` 2.367 e `reports_runtime/` 6.934 arquivos commitados/redigidos).
- Contagem: 27.331 rastreados versus 128.572 no tarball. A diferença é plausível por
  `.gitignore` (parquet/gguf/pdf/bin, `target/`, `open_execution_traces/`), mas **não foi
  verificada** — não afirmar equivalência nem que o live é "o mesmo repo" sem o tarball.
- Não localizei alteração de código nos módulos medidos (freud10d 368, kernel_compute 2.506,
  kuramoto 1.224, sovereign_daemon 2.485 batem com os números do doc antigo); o que mudou é
  maturidade do nativo (M1b/M1c) e artefatos/ambiente do live. Qualquer afirmação de "mudou X
  no live" além disso exigiria o tarball.

### 1.4 Veredito

O live é a fonte de verdade **operacional/protocolar**; o nativo já tem base matemática para
os 7 pilares, mas falta o governor do `sovereign_daemon`, os binários `somatic_daemon`/
`memory_tier_guardian`, o motor C de afeto (não portar) e a unificação de units/ambiente.
A política é: **portar contratos, fixtures e kernels; não portar motores de inferência,
binários, artefatos de build nem literais de ambiente do i5.**

## 2. Inventário e comparação por módulo

### 2.0 Legenda

- **Status**: `Paridade` = comportamento/API mapeada e validada por teste/fixture;
  `Parcial` = contrato ou parte portada, ou referência sem manutenção ativa;
  `Gap` = sem contraparte nativa ou só conceitual.
- **Prioridade**: `Alta` = afeta a malha atual (464D/15 módulos, freud10d, kernel_compute,
  kuramoto, workspace, affect, shadow) ou o control plane; `Média` = operacional/adjacente;
  `Baixa` = periférico/ambiente.
- **Dificuldade**: `Baixa` (poucas linhas, dependências nativas simples), `Média`
  (estado/IPC/SQLite/dependências), `Alta` (kernel/privilégio, eBPF, motor de inferência,
  migração grande).
- **Recomendação**: `Portar` = implementar no nativo com golden/fixture;
  `Estudar` = ler/entender e decidir (provavelmente não portar inteiro);
  `Não portar agora` = motor, binário, artefato ou literais de ambiente.

### 2.1 Base na malha atual (7 pilares)

| Pilar | Módulos live correspondentes | Base nativa | Status | O que faltaria |
|---|---|---|---|---|
| Malha 464D/15 módulos (9 clínicos + 6 regulatórios; ε, Φ/Ψ/σ) | `kernel_compute` (neutrosophic, epsilon, scoring, affect), `src/core/omnimind_transcendent_kernel.py` | `omnimind-kernel-core` (kernel, constants, state, desire, multilattice, quantum_bridge), `omnimind-integration-loop/compute` | Parcial | Kernels pós portados; a grade de 15 módulos, seus dados e a calibração não são código portado — são estado/dados. |
| Freud10D | `freud10d` (368) | `omnimind-kernel-core/src/freud10d.rs` + `omnimind-py/src/kernel_freud10d.rs` | Paridade | Só fechar/spec a divergência de `neutrosophic` (T/F/I) e validar `build_perception` (integração nova). |
| kernel_compute | `kernel_compute` (10 módulos, 2.506) | `omnimind-integration-loop/src/compute/*.rs` + `omnimind-py/src/kernel_compute.rs` | Parcial | Contrato/CI e as 3 `pyfunction` no lado antigo; 4 helpers nativas extra; fixtures do Kilombo. |
| Kuramoto | `sovereign_kuramoto` (1.224) | `omnimind-integration-loop/src/kuramoto/` | Paridade | Reativar os testes inline como fixtures; golden 6/6 já existe. |
| Workspace | `kernel_compute/cxx_workspace` (223) + `SharedWorkspace` implícito | `omnimind-workspace-core` (~8,4k Rust; types/cross_prediction/hot_memory/storage/workspace) | Parcial | Semântica em Rust; a API C++/pybind é referência. Confirmar contrato OMNIHOT1/TTL/pruning. |
| Affect | `affect_engine_c` (1.181) + `integration-loop/compute/affect.rs` (517) | `omnimind-affect` (f64 + Kleene, 28D, Panksepp/Dunker/Soler) | Parcial | Fórmulas portadas; motor C de inferência não. Definir protocolo de injeção (132D). |
| Shadow | `sovereign_daemon` (2.485) + `somatic_daemon` (1.354) + `sovereign_module` (C) | `omnimind-shadow` (Daemon 54: observer/full-twin/auto-failover, ontology/sensors) | Parcial/Gap | Daemon 54 portado; o governor do `sovereign_daemon` e o somático não têm crate. |

Atenção: "464D" é a malha psicanalítica/estatal, não a dimensão do modelo (hidden 64×5120,
GGUF dims são metadados). Não misturar ε (da malha/Quádrupla Federativa) com parâmetros de
quantização ou hidden states.

### 2.2 Tabela por módulo

#### A. `src/kernel` — Rust (crates)

| Módulo | Caminho no live | Linguagem | Contraparte nativa | Status | Pri. | Dif. | Rec. | Justificativa técnica |
|---|---|---|---|---|---|---|---|---|
| `freud10d` | `src/kernel/freud10d/src/lib.rs` (368) | Rust cdylib/rlib + pyo3 0.20/ndarray 0.15 | `omnimind-kernel-core/src/freud10d.rs` + `omnimind-py/src/kernel_freud10d.rs` | Paridade | Alta | Baixa | Manter paridade | Core e surface PyO3 portados (M1c); `neutrosophic` divergente é decisão declarada, não bug; `build_perception` nativo não existe no Kilombo. |
| `kernel_compute` (10 módulos) | `src/kernel/kernel_compute/src/*.rs` (2.506 em 12 arquivos) | Rust cdylib + pyo3 | `omnimind-integration-loop/src/compute/*.rs` + `omnimind-py/src/kernel_compute.rs` | Parcial | Alta | Baixa | Manter paridade/CI | 30/33 nomes em comum; 3 só do Kilombo (já no native root via M1c); 4 só nativas (`record_*_rust`, `materialize_latest_exports_rust`, `register`). Falta contrato/CI e fixtures do Kilombo. |
| `sovereign_kuramoto` | `src/kernel/sovereign_kuramoto/src/{kuramoto,lif,hopf}.rs` (1.224) | Rust | `omnimind-integration-loop/src/kuramoto/` | Paridade | Alta | Baixa | Manter golden | `lif` byte-idêntico; `hopf` só diff de 11 linhas (import/blank); API estática completa; testes inline removidos — reativar como fixtures. |
| `sovereign_daemon` | `src/kernel/sovereign_daemon/src/*.rs` (2.485 em 7) | Rust binário/lib | **Sem crate dedicado**; apenas `omnimind-shadow` (Daemon 54) e governor dentro de `kernel-core` | Gap | Alta | Alta | Estudar/portar incremental | Governor com IPC UNIX, `state_builder` 1.050, storage, sensors, ontology, cmd. `PORTING_LOG` cita crate `omnimind-sovereign-daemon` que não existe no workspace (14 crates). Portar contrato/estado antes do corpo. |
| `somatic_daemon` | `src/kernel/somatic_daemon/src/main.rs` (1.354) | Rust binário (SQLite/ctrlc) | Sem crate; `kernel-core` tem somatic/thermal/os_feedback | Gap parcial | Média | Média | Estudar | Simulação/benchmark somático com estado SQLite; não é hot path do LLM. Portar só o ciclo se houver uso. |
| `memory_tier_guardian` | `src/kernel/memory_tier_guardian/src/main.rs` (583) | Rust binário | Sem crate; `kernel-core` thermal/metabolic | Gap | Média | Baixa | Estudar | Guardian de tiers (RAM/swap/zram/VRAM/PSI) com caminho hardcoded; CLI pequeno, fácil de portar se for usar em bare-metal. |
| `layered_transition` | `src/kernel/layered_transition/engine/` (751) + teste Py | Rust cdylib + Py | `kernel-core` (lineage/compute) parcial | Parcial | Média | Média | Estudar | Engine de transição em camadas; `compute_lineage_sync` já migrado. Mapear engine ↔ `compute` e golden. |
| `langue` | `src/kernel/langue/` (917 em 5) | Rust cdylib pyo3 (memmap2/rusqlite/sha2, `chmod/chattr`) | `omnimind-kernel-core/src/transatlantic.rs` (parcial) | Parcial | Média | Alta | Não portar agora | Handles Banto/Tupi, SQLite/mmap zero-copy e enforcement de filesystem privilegiado; não é caminho do LLM. Estudar contrato de handles. |
| `metrics` | `src/kernel/metrics/` (199 em 3) | Rust cdylib pyo3 (ndarray) | `omnimind-bayesian`/`omnimind-vector` (cosine/L2) | Parcial | Baixa | Baixa | Não portar | Primitivas triviais já cobertas; evitar duplicação. |
| `nsh` | `src/kernel/nsh/` (132 em 2) | Rust cdylib pyo3 (memmap2/libc) | `omnimind-shm` + `workspace-core/hot_memory` (OMNIHOT1) | Parcial | Média | Baixa | Estudar | Shared workspace mmap mutável em `/dev/shm`; OMNIHOT1 já codificado no nativo. Confirmar contrato/TTL e não duplicar. |
| `entropic_memory` | `src/kernel/entropic_memory/` (239 em 1) | Rust | Sem mapeamento claro | Gap | Baixa | Média | Não portar agora | Arquivo único, uso incerto; ler para decidir, sem portar por precaução. |
| `expectation_rs` | `src/kernel/expectation_rs/` (162 em 1) | Rust | `omnimind-integration-loop/src/kuramoto/` (`ExpectationNet`) | Parcial | Média | Baixa | Estudar/portar pequeno | Expectation net/expectativa; portar só o núcleo puro se houver consumo. |
| `ebpf_monitor` | `src/kernel/ebpf_monitor/` (1.417 em 4) | Rust workspace eBPF + userspace | Sem nativo | Gap | Baixa/Média | Alta | Não portar agora | Requer kernel/BPF, CAP_BPF e versão de kernel; não é hot path do LLM. Manter live; reimplementar só o userspace de métricas se necessário. |
| `_archived_legacy_so_20261121` | `src/kernel/_archived_legacy_so_20261121/` (85 em 1) | Legado | — | Gap | Baixa | Baixa | Não portar | Arquivo arquivado explicitamente; preservar para rastro, não integrar. |

#### B. `src/kernel` — C/DKMS e C++/pybind

| Módulo | Caminho no live | Linguagem | Contraparte nativa | Status | Pri. | Dif. | Rec. | Justificativa técnica |
|---|---|---|---|---|---|---|---|---|
| `sovereign_module` | `src/kernel/sovereign_module/sovereign_module.c` (60 KB; ~1.791 com artefatos), `Makefile`, `dkms.conf`, `.ko/.mod/.cmd` | C (GPL-2.0), DKMS | `qemu_kernel_module/omnimind_ternary.c` (escopo diferente) | Gap | Alta (se hardware) | Alta | Estudar | Módulo de kernel expondo `/proc/omnimind/state` e `/intent`, com procfs/DKMS/versão de kernel. Portar o contrato procfs/spec de build, nunca o `.ko`/binário; o nativo tem escopo QEMU/ternário, não o mesmo. |
| `kernel_compute/cxx_workspace` | `.../cxx_workspace/{shared_workspace_core.cpp (175), pybind_workspace.cpp (48), module_state.hpp}` | C++17 + pybind11 | `omnimind-workspace-core` (Rust; types/cross_prediction/hot_memory) | Parcial | Média | Baixa | Estudar/portar como referência de API | A semântica (state/history/cross-prediction causal/TTL) está no Rust; a surface pybind é referência. Não manter dupla implementação; usar o C++ como contrato de comportamento/fixtures. |

#### C. `src/erika/affect_engine_c`

| Módulo | Caminho no live | Linguagem | Contraparte nativa | Status | Pri. | Dif. | Rec. | Justificativa técnica |
|---|---|---|---|---|---|---|---|---|
| `olmoe_affect.c` + `olmoe_base.c` | `src/erika/affect_engine_c/` (784 + 397) | C (OpenMP) | `omnimind-affect` (fórmulas/28D/Kleene) — **não** o motor | Gap | Baixa/Média | Alta | Não portar agora | É um motor de inferência OLMoE em C puro (baseado em `olmoe.c` de Fareed Khan, Apache 2.0) com injeção afetiva por socket UNIX DGRAM (vetor 132D). Não reescrever inferência em Rust; se precisar, usar o motor C original ou llama.cpp. Portar apenas o protocolo de injeção, se necessário. |
| `omnimind_affect_patch.cpp` + headers/bridges/Makefile | `src/erika/affect_engine_c/` | C++/Python/headers | `omnimind-affect` + sockets (sem cliente nativo) | Parcial | Média | Média | Estudar | Patch/injeção e bridges (`affect_socket_client.py`, `omnimind_affect_bridge.py`, `affect_proxy.py`, `olmoe_affect_chat.py`). Padronizar o contrato AF_UNIX 132D e os bridges; o motor permanece C. |

#### D. `systemd/`, `services/` e governança

| Módulo | Caminho no live | Linguagem | Contraparte nativa | Status | Pri. | Dif. | Rec. | Justificativa técnica |
|---|---|---|---|---|---|---|---|---|
| `systemd/units` (20) + units na raiz (15) | `systemd/units/*.service|timer` e `systemd/*.service|timer` (35 arquivos) | unit files (systemd) | `deploy/systemd` (nativo, cobertura parcial) | Gap | Baixa | Média | Estudar/gerar templates | Units com `User=fahbrain`, `/home/fahbrain/...`, `.venv`, `PYTHONPATH`, `/mnt/offload`, `/content/hf_data`. Não portar literais; gerar templates com `Environment`/`WorkingDirectory`/`StateDirectory`/`%h` e testar em VM/container. |
| `services/` (9) | `services/*.service|timer` + `services/chrome-repl/*` | unit files + Node/JS | `deploy/systemd` (nativo) | Gap | Baixa | Baixa | Estudar (não portar chrome-repl) | Somatic/mobile/disk-topology/predictive surface; dependem de ambiente e de serviços externos. `chrome-repl` depende de Chrome/Node — não portar. |
| `AGENTS.md`/`GEMINI.md` | raiz do live | Markdown (governança) | `GIT_SYNC.md`, CI/security (nativo) | Paridade de política | Média | Baixa | Manter/sincronizar | Regras: sanitizar `runtime_config`/`reports_runtime`, branch `sovereign`, perguntar antes do push, sem `push --force`, sem merge automático, veto do Artífice. Não é código; documentar no unification. |

#### E. Cópia e massa fora do escopo de código

| Módulo | Caminho no live | Linguagem | Contraparte nativa | Status | Pri. | Dif. | Rec. | Justificativa técnica |
|---|---|---|---|---|---|---|---|---|
| `omnimind-native/` (cópia) | `omnimind-native/` (171 arquivos, 11 crates) | Rust (snapshot antigo) | raiz `/content/omnimind-native` (14 crates) | Divergente/cópia antiga | Baixa | Baixa | Não portar/usar como referência | Sem M1c (`kernel_freud10d.rs`, 3 `pyfunction`), sem `Cargo.lock`/config/docs de parity; 147 diffs. Só diff histórico. |
| `docs/`, `revisao/`, `runtime_config/`, `reports_runtime/` | raiz do live | Markdown/JSON/SQLite/Parquet/artefatos | docs nativos (parcial) | Não aplicável | Baixa | Baixa | Não portar como código | Corpus/artefatos de operação; sanitizar e extrair apenas dados públicos/esquemas. 12.998 docs + 879 revisões + 9.301 runtime. |
| `scripts/` (7.345) | `scripts/` | Bash/Python/etc. | scripts nativos (parcial) | Não aplicável | Baixa | Média | Não portar em bloco | Orquestração/operação; extrair funções puras/testáveis e fixtures, não replicar 7.345 arquivos. |
| `_archived_legacy_so_20261121` | `src/kernel/...` (ver A) | Legado | — | Gap | Baixa | Baixa | Não portar | Arquivo arquivado. |

### 2.3 Detalhes dos módulos de alta prioridade

**freud10d (368 LOC, pyo3 0.20/ndarray 0.15).** Nativo: `omnimind-kernel-core/src/freud10d.rs`
(constants, apparatus, forward, neutrosophic, build_perception) + surface `omnimind-py/
kernel_freud10d.rs` (`state_dict`, `state_vector`, `topographic_flow`, `structural_conflict`,
`get_10d_metrics`, `tension_history_len`, `tension_window`, `reset`, `version`, INRC,
`neutrosophic_state`, `freudian_values_from_state`, `register`, helpers golden). Status:
core + surface portados; `neutrosophic()` continua independente e divergente por decisão
(Kilombo: T=|state|, F=tension_penalty global, I=max(0,1−T−F); nativo: T=min(|state|,1),
I=1−T, F com evidência independente; soma 1+F). Recomendação: manter paridade, registrar a
divergência e aguardar spec canônica; não "consertar" sem decisão.

**kernel_compute (2.506 LOC em 12 arquivos).** Módulos: `affect` 517, `scoring` 314,
`neutrosophic` 319, `temporal` 306, `epsilon` 290, `phi_constants` 278, `desire` 137,
`sigma` 124, `maat` 84, `phi_engine` 40, `lib` 97. Nativo: `omnimind-integration-loop/
src/compute/` com os mesmos 10 nomes + `omnimind-py/src/kernel_compute.rs` (surface). 30/33
nomes comuns; 3 só do Kilombo (`neutrosophic_three_region_encode`, `neutrosophic_edge_admissible`,
`neutrosophic_filtration_nested_ok`) — as três estão no native root (M1c); 4 só nativas
(`record_somatic_snapshot_rust`, `record_vagus_event_rust`, `materialize_latest_exports_rust`,
`register`). Recomendação: manter paridade + CI; fechar a cópia antiga; congelar tolerâncias
(f64 ≤ 1e-12 para phi; 1e-7 para kernel_compute).

**sovereign_kuramoto (1.224).** `kuramoto` 435, `lib` 385, `hopf` 220, `lif` 184. Nativo:
`omnimind-integration-loop/src/kuramoto/` + `kuramoto.rs`. `lif` byte-idêntico; `hopf` só
removendo `use ndarray::linalg::Dot;` e uma linha em branco. Golden 6/6 já executados
(incl. `run(0)` determinístico, triad empty/bounded, R sincronizado=1, círculo ≈0, coupling
forte). Recomendação: manter; reativar os testes inline como fixtures e documentar
`set_phases`/hyper_coupling como comportamento herdado.

**Workspace (`cxx_workspace`, 223 C++).** `shared_workspace_core.cpp` 175 + `pybind_workspace.cpp`
48 + `module_state.hpp`; API: `write_module_state`, `read_module_state`, `read_module_metadata`,
`get_all_modules`, `get_module_history`, `compute_cross_prediction` e `..._causal`.
Nativo: `omnimind-workspace-core` (~8,4k Rust; `types`, `cross_prediction` com PCA/Granger/TE/MI/Φ*,
`hot_memory` OMNIHOT1, `storage` SQLite/Parquet/Qdrant, `workspace` com TTL/pruning/Φ/Ψ/σ).
Recomendação: usar o C++ como referência de contrato e fixtures; não duplicar em C++.

**Affect (`affect_engine_c`, 1.181 C/C++).** `olmoe_affect.c` 784 + `olmoe_base.c` 397 é motor
OLMoE em C (baseado em olmoe.c, Apache 2.0) com injeção afetiva 132D via `AF_UNIX`/`SOCK_DGRAM`,
`PATCH_INSTRUCOES.md`, bridges e `omnimind_affect_patch.cpp`. Nativo: `omnimind-affect`
(dual-track f64 + Kleene TUF/TRMU/Tryte, 28D, Panksepp Hamming [7,4,3], Dunker/Soler) e
`integration-loop/compute/affect.rs` (517). Recomendação: não portar o motor; portar/validar o
protocolo de injeção e as fórmulas; manter o motor C original se houver necessidade de inferência C.

**Shadow/Daemon 54 vs `sovereign_daemon`.** `omnimind-shadow` cobre o Daemon 54 Gêmeo
(observer, full-twin, auto-failover, ontology, sensors, kernel_ternary; ~19 testes) — não o
governor do `sovereign_daemon` (2.485: `cmd` 482, `ipc` 104, `main` 284, `ontology` 180,
`sensors` 213, `state_builder` 1.050, `storage` 172). O governor tem IPC UNIX, construção de
estado a partir de `/proc`/snapshots e persistência; não há crate nativo equivalente.
Recomendação: estudar, mapear o contrato IPC/estado e portar incremental (começar por leitura
de `/proc`/OMNIHOT1 e ontologia), não reescrever 2.485 LOC de uma vez.

**`sovereign_module` (C/DKMS).** `sovereign_module.c` ~60 KB expõe procfs (`/proc/omnimind/state`,
`/intent`) e é buildado por DKMS; há `.ko`/`.mod`/`.cmd` de build no diretório. Nativo tem
`qemu_kernel_module/omnimind_ternary.c` (escopo QEMU/ternário) e `kernel_module/omnimind_ternary.c`
— não o mesmo. Recomendação: estudar; portar só o contrato procfs/spec de build se o alvo for
bare-metal; nunca portar artefatos compilados.

### 2.4 O que já foi portado (paridade) — evidências

- **M1b (golden)**: 6/6 Kuramoto (`kuramoto_golden.rs`, incluindo os casos inline do Kilombo,
  triad empty/bounded e `run(0)` determinístico), 6/6 freud10d (forward de 3 passos, divergência
  de neutrosophic, `build_perception` v1/v2, `to_x1000`/format + 2 existentes) e 3 golden de
  `kernel_compute` no módulo existente (+4 de `kernel_shadow`; `cargo test -p omnimind-py
  --lib --no-default-features` → 7/7). Teste `hopf_monitor_and_lif` passa.
- **M1c (API)**: surface PyO3 `Freud10DApparatus`/`freudian_values_from_state` (state_dict,
  topographic/structural, metrics, tension window/len, reset, version, INRC, `neutrosophic_state`
  na convenção Kilombo) + as 3 `pyfunction` do `kernel_compute`; helpers 11/11; smoke
  `scripts/smoke_freud_pyo3.sh` OK; CI `.github/workflows/parity.yml`.
- **Kuramoto**: `lif` byte-idêntico; `hopf` diff de 11 linhas (remoção de `use ndarray::linalg::Dot;`
  e linha em branco), sem mudança semântica aparente; API estática completa; wrappers PyO3
  cobrem solver, LIF, LIF batch, Hopf e `register`; extra nativo `ExpectationNet`.
- **kernel_compute**: 30/33 nomes em comum; 3 só do Kilombo (já no native root) e 4 só nativas.
- **workspace**: `omnimind-workspace-core` portou `SharedWorkspace` (6.360 linhas Python →
  ~8,4k Rust) com `types`, `cross_prediction` (PCA, VAR(p) Granger, TE gaussiana/discreta, MI,
  Φ*), `hot_memory` (OMNIHOT1/SHA-256/gzip), `storage` (SQLite/JSONL/Parquet/Qdrant) e
  `workspace`; `hot_memory` é compatível com `omnimind-shm` (per PORTING_LOG).
- **affect**: dual-track f64/Kleene, `AffectFrame28`, Panksepp 7-sistema Hamming [7,4,3],
  Soler/Dunker, classificação `Trit` (Zero/TRMU não colapsa para 0.0).
- **shadow**: Daemon 54 (observer/full-twin/auto-failover, 10-pillar ontology, 12 biosensors,
  19 testes) — não o governor do `sovereign_daemon`.
- **Outros**: `omnimind-bayesian` (ELBO, VAR(p) Granger, TE, PCA, BLAS opcional),
  `omnimind-iit` (Φ*/Φ_G gaussianos, MIP exaustiva/espectral), `omnimind-shm` (OMNIHOT1),
  `omnimind-ternary`/`septenary`/`consciousness`/`admissibility`/`vector`, `omnimind-py` (PyO3).

### 2.5 Gaps reais, priorizados

1. **`sovereign_daemon` sem crate** (2.485 LOC; IPC, `state_builder` 1.050, storage, sensors,
   ontology, cmd). Impacto alto se o daemon for control plane; dificuldade alta para corpo,
   média para contrato. Ação: mapear IPC/estado/procfs e portar incremental.
2. **`somatic_daemon` (1.354) e `memory_tier_guardian` (583)** sem crates. Operacionais;
   dificuldade média/baixa. Ação: estudar; portar só se houver uso em bare-metal/VM.
3. **`langue` (917)/`nsh` (132)/`entropic_memory` (239)/`expectation_rs` (162)/`metrics` (199)**:
   pequenos, mas `langue` é privilegiado (`chmod/chattr`) e `nsh` depende de mmap. Ação:
   não portar em bloco; mapear contratos e decidir por consumo.
4. **`cxx_workspace`**: sem C++ no nativo; a API pybind deve ser contrato, não implementação
   paralela. Ação: usar como referência/fixtures.
5. **`affect_engine_c`**: motor OLMoE em C — não portar; só protocolo de injeção 132D.
6. **`systemd`/`services`**: 35 unit files com `/home/fahbrain`, `user fahbrain`, `.venv`,
   `PYTHONPATH`, `/mnt/offload`, `/content/hf_data`. Ação: templates parametrizados, não literais.
7. **`PORTING_LOG.md` desatualizado**: cita `omnimind-sovereign-daemon` e `omnimind-py` como
   crates/arquivos que não existem ou mudaram; corrigir docs (não código).
8. **Cópia `omnimind-native/` do live é antiga** (sem M1c) e 147 arquivos diferem do nativo.
   Risco de usar como referência. Ação: definir fonte única (raiz nativa) e arquivar a cópia.

## 3. O que NÃO portar e por quê

| Ativo | Por quê | O fazer no lugar |
|---|---|---|
| Motor OLMoE C (`olmoe_affect.c` 784 + `olmoe_base.c` 397) | Motor de inferência independente, pesos OLMoE, baseado em `olmoe.c` (Apache 2.0); não é o caminho do nativo (llama.cpp/27B). Reescrever inferência em Rust é anti-pattern. | Manter o motor C original; se precisar de injeção, implementar/validar o protocolo AF_UNIX 132D no cliente/nativo. |
| `sovereign_module.ko`, `.o`, `.mod`, `.cmd` e binários precompilados | Artefatos de build/versão de kernel; não são portáveis e podem conter caminhos/paths internos. | Manter `Makefile`/`dkms.conf` como spec; compilar no alvo; portar só o contrato procfs se necessário. |
| `ebpf_monitor` (1.417) | Requer kernel/BPF, CAP_BPF e arquitetura/versão de kernel; não é hot path do LLM. | Manter live; se necessário, reimplementar só o userspace de coleta/métricas. |
| Units/services com `/home/fahbrain`, `User=fahbrain`, `.venv`, `PYTHONPATH`, `/mnt/offload`, `/content/hf_data` | Ambiente específico do i5/operador; literais quebram em outra máquina/container. | Templates systemd com `Environment`/`WorkingDirectory`/`StateDirectory`/`%h` e variáveis; teste em VM/container. |
| `chrome-repl` (Node/Chrome) | Depende de Chrome/playwright/ambiente de UI; não é kernel/LLM. | Manter como ferramenta de QA/UI; não portar. |
| Ativos sem GPU/hardware: `finance-scout`, `asteroid-refresh`, `poincare-blanket`, `p2p`, `devbrain`, `hash-aliens-gateway`, `headless-federation`, `disk-topology-scanner`, `mobile-monitor`, `psi-maintainer`, `kernel-cve-*`, `necromancy-*`, `transition-pack-*` | Dependem de serviços externos, agendamento ou hardware (rede/móvel/disco/CVE/P2P); muitos são batches/timers. | Catalogar como operações; portar apenas a lógica pura (ex.: scanner de disco) se houver valor e teste. |
| `runtime_config/` + `reports_runtime/` (9.301 arquivos) e `docs/` + `revisao/` (13.877) | Dados/artefatos/documentação, não código; podem conter segredos/caminhos/pesos. | Sanitizar; extrair esquemas/metadados/fixtures públicos; não commitar grandes binários nem artefatos sensíveis. |
| `_archived_legacy_so_20261121` (85) | Legado arquivado explicitamente. | Preservar para rastro; não integrar. |
| Cópia `omnimind-native/` do live (171) | Snapshot antigo, sem M1c, 147 diffs do nativo atual. | Não usar como referência; usar só para diff histórico; fonte única = raiz nativa. |
| `target/`, `.rlib`, `.so`, `.o`, `*.ko` | Build artifacts, não fonte. | Nunca portar; build no alvo/CI. |
| `scripts/` (7.345) em bloco | Orquestração/operação heterogênea; replicar tudo cria duplicação e drift. | Extrair funções puras/testáveis e fixtures; portar só o que a malha consome. |

## 4. Pontos de atenção para unificação

### 4.1 O que é seguro unificar (só código/funções/dados públicos)

- **Constantes/fórmulas**: phi/zander, neutrosophic, epsilon/maat/sigma/temporal, kuramoto,
  affect 28D; sintaxes de `f64`/Kleene já mapeadas.
- **Protocolos**: OMNIHOT1 (magic 8B + lens BE + JSON + gzip + SHA-256), socket UNIX DGRAM de
  afeto 132D, procfs `/proc/omnimind/state|intent` (só se o alvo for bare-metal), ABI PyO3/ctypes.
- **Fixtures/golden**: kuramoto 6/6, freud10d 6/6, kernel_compute 3+4; tolerâncias declaradas
  (f64 ≤ 1e-12; kernel_compute 1e-7; export MPS 0.0013).
- **Esquemas/dados públicos**: NPZ (`vectors` f16 64×5120, chaves/`model`/`ts`/`task`), JSON/
  JSONL/SQLite/Parquet de métricas, manifestos SHA256, datasets/papers com licença/atribuição.
- **Docs técnicos** e literatura (com CC-BY-NC-ND/CC-BY e atribuição).

### 4.2 O que sanitizar antes de publicar/commitar

- Tokens/chaves (HF, GitLab, Sonar, API de LLM), IPs/hostnames, caminhos absolutos
  (`/home/fahbrain`, `/content/...`, `/mnt/offload`, `/content/hf_data`), nomes de usuário/host,
  IDs de sessão/execução, caminhos de modelos/GGUF.
- Strings U/S em NPZ (redigir preservando arrays numéricos); SQLite/Parquet; binários não-NPZ
  em UTF-8/16/32; manifesto com SHA256 em 0600.
- Nunca commitar: `.env`, `*.pem`, `*.key`, `*.token`, `*.sqlite`, `runtime_config/
  open_execution_traces/`, `reports_runtime` sensível, `target/`, artefatos `.ko/.o/.so`.
- Regras: sanitizar **antes** do commit (live: `scripts/security/sanitize_runtime_artifacts.py`;
  nativo: `path_safety`/backup), não imprimir segredos, usar `source /content/load_secrets.sh`
  sem echo e rotacionar após uso. Git: branch `sovereign`, commits descritivos, perguntar antes
  do push, sem `push --force`, sem merge automático, veto do Artífice; reports separados e
  rotulados `report:`; nunca substituir commit de código substancial.

### 4.3 Decisões/ambiguidades a resolver (não tratar como bug automaticamente)

- **`neutrosophic` de freud10d**: Kilombo T=|state|, F=tension_penalty global, I=max(0,1−T−F);
  nativo T=min(|state|,1), I=1−T, F com evidência independente (soma 1+F). Precisa de spec
  canônica; divergência declarada, não bug.
- `hyper_coupling` sem normalização por densidade e `set_phases` sem normalizar fases:
  comportamento herdado/documentado; spec pendente.
- `build_perception` nativo (JSON → vetor 128, modos v1/v2) não tem equivalente no Kilombo
  `freud10d` — integração nova; validar antes de afirmar paridade.
- `PORTING_LOG.md` está desatualizado (crate `omnimind-sovereign-daemon` inexistente; nomes de
  arquivos mudaram). Corrigir docs.
- Cópias: live `omnimind-native/` antiga vs raiz nativa (147 diffs). Definir fonte única e
  arquivar a cópia; não sincronizar ambas.
- Versões: live `VERSION` 2.0.0 vs workspace nativo 0.1.0. Alinhar política de versão; não
  prometer compatibilidade numérica total.
- 464D ≠ 5120 ≠ 64×5120; ε (malha/Quádrupla) ≠ parâmetros/quantização. Documentar o sujeito
  de cada "malha" (psicanalítica, hidden states do LLM, MPS quântica).

### 4.4 Dados públicos vs privados

- **Público**: datasets/papers/admissibility CC-BY, métricas sintéticas, fixtures, código com
  licença, docs técnicos. Publicar em HF/repósito só com dados públicos/citáveis.
- **Privado**: tribunal, dados operacionais, `runtime_config`/`reports_runtime` sensíveis;
  `HF_TOKEN` em 0600/cache não symlink; subir só para store privado/GDrive, nunca público;
  path safety (`O_NOFOLLOW`, roots canônicas, writes atômicos).
- **Publicar**: README/mapeamento/fixtures/documentation e código com licença; **não**
  publicar pesos, `.ko/.so`, artefatos de build, caminhos internos ou dados privados.

## 5. Convenção de docstrings duplas pt-BR (com 2 exemplos)

**Definição.** "Docstring dupla" = um único docstring com **duas partes**, ambas em pt-BR:

1. **Resumo** — uma linha imperativa, termina em ponto, ≤ 88 caracteres, sem "should"/ideal
   vago. Descreve o que a função faz, não o que deveria fazer.
2. **Detalhamento** — parágrafo(s) com contrato: entradas, unidades, saídas, tolerâncias,
   erros, efeitos colaterais/persistência e limitações conhecidas. Se houver muitos parâmetros
   retornos, usar `Args`/`Returns`/`Raises` em pt-BR (ou `:param:`/`:return:`).

Regras: identificadores, nomes de API e fórmulas permanecem em inglês/LaTeX; prosa em pt-BR;
sem tradução literal, sem primeira pessoa, sem repetir a assinatura; documentar comportamento
real (incluindo limitações), não intenção; incluir exemplo só quando não for óbvio. Aplicar a
novas APIs de `crates/omnimind-*`, funções expostas em `omnimind-py` e scripts novos; não
reescrever histórico.

**Exemplo 1 — Rust (`omnimind-py`, helper interno).**

```rust
/// Limita um valor real ao intervalo fechado [0, 1].
///
/// Usado como normalização de entradas de payload (afeto, phi, epsilon). Valores abaixo de
/// 0 viram 0 e acima de 1 viram 1; `f64::clamp` propaga NaN, então o chamador deve
/// sanitizar non-finite antes de chamar. Não persiste estado e não altera o input.
fn clip01(x: f64) -> f64 {
    x.clamp(0.0, 1.0)
}
```

**Exemplo 2 — Python (`omnimind-py`, `#[pyfunction]` do kernel_compute).**

```python
def neutrosophic_three_region_encode(
    x: float,
    ref_val: float,
    half_width: float,
) -> tuple[float, float, float]:
    """Codifica um scalar nas três regiões neutrosofícas T, I e F.

    A distância normalizada é d = |x - ref_val| / half_width (com half_width no mínimo
    1e-12). T = clip01(1 - d); I = clip01(1 - |2T - 1|); F = clip01(d - 0.5). Retorna
    (T, I, F) em [0, 1]; a soma pode exceder 1 quando há evidência independente de
    falsidade. Não persiste estado e não valida o tipo do payload além do coercível.
    """
```

Checklist rápido: resumo pt-BR ≤ 88 chars e com ponto; detalhe com contrato/unidades/
tolerância/erros; sem afirmar paridade não testada; exemplo só se não óbvio; sem duplicar
comentário de implementação; revisar em revisão de código.