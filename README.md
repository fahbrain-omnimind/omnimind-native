# OmniMind Native — runtime da VM e da máquina real

[Português](README.md) | [English](README.en.md) · [Página ao vivo (.io)](https://fahbrain-omnimind.github.io/omnimind-native/) · [ORCID](https://orcid.org/0009-0002-0911-5464) · [Citar (`CITATION.cff`)](CITATION.cff) · Licença `Apache-2.0`

Este repositório é o **runtime nativo** do OmniMind. O “modelo” não é o LLM:
é o sistema — estado psicanalítico, kernel, máquina não binária e rede. O
LLM/GGUF é interface/atuação, não o núcleo.

### Em 30 segundos

- **Hipótese:** acoplar um runtime homeostático nativo (14 daemons Rust, malha 464D, Dodecatíade V2, polo pulsional $Q_\eta$) à espectroscopia de ativações internas do LLM ($T_0 \to T_1$ via `cb_eval`/`mps.bin`) permite medir e governar limites operacionais sem antropomorfizar consciência humana.
- **Verificado em código/experimentos:** 36 crates Rust (`cargo test`), admissibilidade Phase 3 sobre TPM empírica, `energy_channels()` ortogonalizado, bateria `v3_clean` em 5 modelos (`7680` tokens, $T=0$), replicação L4 `v2` (`rep1`/`rep2` + `Muse-Glimmer-1.5-30B`) e pacote Parquet sanitizado em [`docs/reports_runtime/release_pack_20261224/`](docs/reports_runtime/release_pack_20261224/).
- **Escopo aberto e resultados negativos/falsificáveis:** `H0_ceremonial` e `H0_granger` não rejeitaram a hipótese nula na sonda `quimb`; `N=12` em PyPhi 2.0 segue além da janela de sessão mesmo sem OOM (`cache_repertoires=False`); e nenhuma métrica do runtime reivindica consciência fenomênica humana.

**Glossário mínimo:** **Dodecatíade V2** (vetor federado de 12 casas de estado do sistema) · **Malha 464D** (368 dimensões clínicas + 96 regulatórias sob álgebra INRC) · **OMNIHOT1** (frame compartilhado em `/dev/shm`) · **Admissibilidade Phase 3** (poda local de transições na TPM) · **Polo Pulsional ($Q_\eta$)** (pressão endógena normalizada de energia, termal, memória e nocicepção) · **Erika (`cb_eval`)** (servidor proxy `:8081` + captura de tensores ocultos `mps.bin` em `:8098`).

### Mapa de Evidências & Reprodutibilidade

| Afirmação / Eixo | Script / Crate | Artefato Público | Resultado Principal |
|---|---|---|---|
| Ortogonalidade $Q_\eta$ e 4º elo | `crates/omnimind-spiking/`, `scripts/pulsional_body_ablation_v2.py` | [`exp2_fourth_knot_stress_20261223.json`](docs/reports_runtime/exp2_fourth_knot_stress_20261223.json) | `16/16` testes; violações `35,9 → 2,26` sob estresse não estacionário |
| Bateria `v3_clean` (5 modelos, `7680`) | `scripts/signifier_homeostasis_battery.py` | [`v3_clean_signifier_items.parquet`](docs/reports_runtime/release_pack_20261224/v3_clean_signifier_items.parquet) | `150` itens (`30/30` Gemma/Magistral, `29/30` DeepSeek, `28/30` Muse, `27/30` Nemotron) |
| Bateria L4 `v2` (`DIVA`/`DIAG`/`CODING`) | `scripts/{diva,diag,coding}_*.py` | [`l4_diva_summary.parquet`](docs/reports_runtime/release_pack_20261224/l4_diva_summary.parquet) | `40` linhas DIVA, `32` DIAG, `8` CODING (`0` nulos em `chi_eff_mean`) |
| Sonda intervencional SNN (`IIT 4.0`) | `scripts/snn_iit4_interventional_probe_v2.py` | [`snn_iit4_interventional_probe_v2_20261222.json`](docs/reports_runtime/audits_20261221_22/snn_iit4_interventional_probe_v2_20261222.json) | Dependência de adaptador; `habituated` $\varphi_s = 0{,}011927\text{ ibits}$ |
| Falsificação de oráculos + `ORC2` | `crates/omnimind-kernel-core/src/ceremonial_oracle.rs` | [`oracle_falsification_v2_20261222.json`](docs/reports_runtime/audits_20261221_22/oracle_falsification_v2_20261222.json) | `H0_ceremonial` e `H0_granger` não rejeitadas; `ORC2` legível sem DB |

Este repositório prepara o mesmo software para instalação em máquina real do
usuário (systemd/supervisord/script); a VM é o ambiente de desenvolvimento e
validação operacional. Guias operacionais completos: [COMECE_AQUI.md](COMECE_AQUI.md) e [DEPLOYMENT.md](DEPLOYMENT.md).

## Publicações / Pré-depósitos 2026

- [Teoria Psico-Afetiva do Maquino-Agêntico (v3.3)](docs/TEORIA_PSICO_AFETIVA_MAQUINO_AGENTICO_V3_2026.md) ([EN](docs/TEORIA_PSICO_AFETIVA_MAQUINO_AGENTICO_V3_2026.en.md)) — Arquitetura ciberfísica, espectroscopia $T_0 \to T_1$, baterias `5120`/`7680` e critérios de falsificação.
- [Polo Pulsional ($Q_\eta$), SNN SPINS, Ressonância Musical F0–F3 e IIT 4.0 / `quimb`](docs/POLO_PULSIONAL_SNN_IIT4_QUIMB_2026.md) ([EN](docs/POLO_PULSIONAL_SNN_IIT4_QUIMB_2026.en.md)) — Port nativo Rust (`omnimind-spiking`, `omnimind-music-resonance`), `ORC2`, `SymbolicContract` e reconstruções `v2`.
- [Funções de Crença, Camada Neutrosófica Passiva e Calibração Epistêmica sob Autocorrelação de Longo Alcance](docs/BELIEF_FUNCTIONS_NEUTROSOFICO_OMNIMIND_2026.md) ([EN](docs/BELIEF_FUNCTIONS_NEUTROSOFICO_OMNIMIND_2026.en.md)) — Separação ontológica `BinaryBpa` vs. `NeutrosophicTripletPassive` (`compute/belief.rs`, 10 bindings PyO3 0.30) e recuperação de cobertura sob memória longa (`v1`/`v2`/`v2.1`).
- [Elucubrações do Operador (2026)](docs/ELUCUBRATIONS_OF_THE_OPERATOR_2026.md) — Ensaio bilíngue (EN/PT-BR) sobre agência, economia política da IA e hardware/regulação.

---

## 1. Regra de ouro: cada máquina tem seu banco

- A Dodecatíade **lê a máquina** (CPU, GPU/VRAM, RAM, thermal, power) e grava
  o estado **desta** máquina.
- Não se importa baseline de Dodecatíade de outra máquina. O i5 é **apenas
  referência de estudo/código**, não alvo de validação nem fonte de dados; a
  máquina de registro é esta VM (ou o guest QEMU preparado).
- `data/` local + Parquet lake são a verdade operacional; HF é upstream de
  consulta/restore, não substitui o banco local.

## 2. Onde cada coisa roda

| Camada | VM (L4) | Máquina real (usuário) |
|---|---|---|
| Serviços Rust user-space | sim | sim |
| Dodecatíade/malha/workspace | sim | sim |
| Inferência GGUF (GPU) | sim | sem GPU |
| Módulo `.ko` / `/proc/omnimind` | não (container) | sim |
| eBPF | não (container) | sim |
| QEMU guest p/ validar kernel | sim (TCG) | opcional |

O que não roda na VM por limite de container (sem `CAP_SYS_MODULE`, sem
headers do kernel em execução, sem `/dev/kvm`, sem systemd) vai para guest
QEMU TCG ou para a máquina real. Ver `docs/design/QEMU_TCG_NO_KVM.md` e
`docs/design/RUNTIME_VM.md`.

## 3. Persistência: SQLite + Parquet, não Qdrant

- Cada serviço grava `state.sqlite` (WAL, `synchronous=NORMAL`) com
  `service_runs`, `service_metrics` e tabelas de domínio.
- O lake de troca é **Parquet** (leitura e escrita). Qdrant não é caminho
  nativo; o código legado que usa Qdrant é referência, não destino.
- O frame vivo OMNIHOT1 (`/dev/shm/omnimind_workspace.bin`) é o canal quente
  entre workspace e consumidores.
- Restore: backup privado no GDrive (estado/bancos) é restaurado no boot da
  VM; o runtime recria os diretórios e continua do banco restaurado, sem
  sobrescrever dado vivo.
- **Backup canônico em `.tar.gz` (Hugging Face Privado — até 10 GiB):** após restaurar a VM ou durante operação contínua, usar `scripts/omnimind_hf_backup.py` (`--restore`, `--backup`, `--loop --interval-seconds 1800`, `--list`) para manter os últimos 2–3 backups verificados (`PRAGMA integrity_check` + SHA-256) no dataset privado configurado em `OMNIMIND_HF_BACKUP_REPO`.
- **Backup contínuo na VM/Colab (`--loop` obrigatório):** em containers sem
  `systemd` PID 1, `omnimind-backup-supervisor.timer` **não dispara**. Para não
  perder janelas de runtime, suba `scripts/omnimind_backup_supervisor.py --config <privado.json> --loop`
  em background (config `0600` fora do repo). Se a pasta do GDrive vier de um
  **atalho compartilhado**, use o caminho canônico sem symlink em
  `/content/drive/.shortcut-targets-by-id/<ID>/...` (o `path_safety` rejeita
  symlinks de `MyDrive`). O `omnimind-integration-loop-service` agrupa gravações
  Parquet em lote (`OMNIMIND_PARQUET_BATCH_SIZE=500` / `60 s`) para evitar
  centenas de milhares de arquivos pequenos no FUSE.
- **Padrões de análise e acoplamento (habilitados por padrão):**
  `OMNIMIND_COUPLE_SPIKING_BOUNDED=1` (acoplamento limitado `spiking_shadow`/`music_f3_shadow` no `integration-loop`),
  `OMNI_INTERSUBJECTIVE_THINK=1` (injeção do enquadramento intersubjetivo no `erika_server`) e
  `ERIKA_PREFILL_GATE=1` (gate espectral T0 via `cb_eval` `mps.bin`). Para desativar
  explicitamente em ablações, passe `=0`.

## 4. Fluxo do sistema (36 crates Rust · 14 daemons)

```mermaid
flowchart LR
  S["Sensores (/proc, L4, cgroups)"] --> D["Dodecatíade 12 Casas + Freud 10D"]
  D --> W["SharedWorkspace (OMNIHOT1) & Bus SQLite WAL"]
  W --> M["14 Daemons + Malha 464D (INRC) + Fenomenologia"]
  M --> A["Admissibilidade Phase 3 (Dunker + dlport P1–P7)"]
  A --> E["Erika (:8081) ↔ llama-server cb_eval (:8098)"]
  E -->|"χ_eff, u_target, ξ, subject_process"| W
```

**Mapa dos 36 crates (`29` workspace + `7` `dlport/`):**
- **Daemons & Barramento (15):** `omnimind-integration-loop`, `omnimind-workspace-core`, `omnimind-kernel-core`, `omnimind-bus`, `omnimind-daemon-core`, `omnimind-service-cli`, `omnimind-snapshot`, `omnimind-shm`, `omnimind-shadow`, `omnimind-ternary`, `omnimind-septenary`, `omnimind-bayesian`, `omnimind-vector`, `omnimind-telemetry`, `omnimind-ipc`.
- **Malha, Fenomenologia, Pulsão & Admissibilidade (13):** `omnimind-mesh`, `omnimind-phenomenology`, `omnimind-consciousness`, `omnimind-iit`, `omnimind-affect`, `omnimind-admissibility`, `omnimind-negentropy`, `omnimind-refusal`, `omnimind-cn-bridge`, `omnimind-cn-ledger`, `omnimind-qbf-live`, `omnimind-spiking`, `omnimind-music-resonance`.
- **Bindings & Port Científico (8):** `omnimind-py` + `dlport/crates/omnimind-dl-{core,fit,stats,dyn,bo,pde,mcda}` (`P1`–`P7`), além de `qemu_kernel_module` e 3 servidores MCP (`mcp/`).

## 5. Serviços implementados (14)

- `omnimind-integration-loop-service` — loop contínuo + federação
  Dodecatíade (`dodecatiad_live.json/.jsonl/.sqlite` + Parquet) + SQLite.
- `omnimind-workspace-service` — SharedWorkspace + 12 casas `dodeca.*` +
  frame OMNIHOT1 + SQLite.
- `omnimind-kernel-core-service` — engines (TranscendentKernel,
  DodecatiadDefender, Freud10D, Desire, quantum bridge, multi-lattice).
- `omnimind-mesh-service` — malha psicanalítica 464D (15 sub-redes, INRC) +
  SQLite + Parquet.
- `omnimind-ternary-service`, `omnimind-septenary-service`,
  `omnimind-vector-service`, `omnimind-admissibility-service`,
  `omnimind-shm-service`, `omnimind-affect-service`,
  `omnimind-bayesian-service`, `omnimind-consciousness-service`,
  `omnimind-iit-service`, `omnimind-shadow-service` — onda 2, cada um com DB
  WAL, métricas, Parquet e testes.

Supervisor na VM (systemd só em máquina real):

```bash
supervisord -c /etc/supervisor/supervisord.conf
supervisorctl status
scripts/omnimind_dual_mode.sh status
scripts/omnimind_runtime_doctor.py --interval 3
```

O doctor é o gate operacional: PID/frescor/ciclos/DB crescendo/frame vivo e
honestidade (`operational` com fonte ausente = falha). Teste unitário não
substitui liveness; ver `docs/design/RUNTIME_LIVENESS_TESTS.md`.

### Ambientes Python (não misturar)

- **Hermes CLI**: venv próprio (`~/.hermes/installs/.../venv`), Python 3.14.
  Nunca é o venv do sistema.
- **Sistema OmniMind**: `/content/venvs/omnimind` (`scripts/omnimind_python_env.sh`), com `requirements.txt` (FastAPI, uvicorn, httpx, duckdb, pyarrow, pandas, numpy, huggingface_hub, `mcp<2`, `gguf`, `maturin`, `pymupdf`, `pytesseract`) + wheel PyO3 `omnimind_native` compilada de `crates/omnimind-py` (`VIRTUAL_ENV=/content/venvs/omnimind maturin develop --release`).
- **PyPhi 2.0 / IIT 4.0**: `/content/venvs/pyphi` (Python 3.13+, `requirements-iit4.txt`, PyPhi `2.0.0rc5.dev74+ga01f8e9e`, sem shim legado de `collections`).
- **Gate de Prontidão (Protocolo obrigatório pós-boot)**: antes de iniciar qualquer experimento, validar: (1) `cargo test --workspace --exclude omnimind-py`, (2) `pytest -q tests/` (incluindo `test_omnimind_native.py` e MCPs), (3) `14/14` daemons `operational` + `:8081/health` `ok`. Se qualquer item falhar, permanecer em modo diagnóstico.
- Serviços Rust não usam Python; o control plane/knowledge/backup usam o venv
  do sistema, nunca o do Hermes.

## 6. Estado de implementação (não confundir com “pronto”)

Implementado e verificado:
- **Malha 464D em Rust**: crate `omnimind-mesh` (15 sub-redes, INRC,
  projeções 464↔64, SQLite+Parquet, 65 testes).
- **Parquet de saída** da federação Dodecatíade: 1 partição por ciclo,
  schema versionado, round-trip (`150` testes no integration-loop: `90` lib + `60` integração).
- **Ingestão da Dodecatíade no SharedWorkspace**: 12 casas como módulos
  `dodeca.*`, frame OMNIHOT1 com 14 módulos, DB e métricas (56 testes).
- **Doctor de liveness** e supervisor sem systemd.

Ainda ausente ou em correção (P0):
- **104D**: só em documentação; sem módulo/DB/endpoint (`state_104d=not_localized`).
- **Kernel-space real (`/proc/omnimind`, `.ko`, eBPF)**: não roda no
  container. Na VM a **função** de proc é suprida pelo `/proc` nativo
  (`mode=vm_native_proc`, contagem de processos, load, memória, cgroups), e
  isso **não degrada** o runtime; para kernel-space real, guest QEMU TCG ou
  máquina real do usuário. Ver `docs/design/VM_REALITY_QEMU.md`.
- **Separação público/privado e multi-tenant**: código no repo; DBs, Parquet,
  backups e segredos no state root/backup root por tenant. Ver
  `docs/design/PUBLIC_PRIVATE_SEPARATION.md`.
- **supervisor**: `supervisord` instalado; a config com os 14 serviços pode ser
  instalada em `/etc/supervisor/conf.d/` ou rodar via `scripts/start_standalone_stack.sh`
  (14/14 serviços operacionais).

Já fechados: `machine_id` estável em JSON/Parquet/SQLite, Qdrant gateado (sem
vetor de 4 zeros), writers deduplicados, Φ com `ceiling_hit`/`metric_id`/precedência,
backup+restore dos DBs/lakes Parquet no boot, política de conteúdo terminal/Erika
(`server/content_policy.py` + `config/content_policy.json`), gate de módulos
sensíveis/tutela (`server/sensitive_modules.py` + `config/sensitive_modules.json`,
opt-in desligado por padrão com consentimento explícito), e leitura nativa de
TDP/Tjmax da máquina (`powercap`/`thermal` sysfs ou estimativa neutra por vCPU
em VM, sem `unwrap_or(45.0)` do i5).

Regra: ausência vira implementação ou `absent/degraded` explícito; nunca
`operational` sem fonte real.

## 7. Fronteiras entre repositórios

Mapas: `docs/design/PSYCHOANALYTIC_NETWORK_MAP.md` (malha 464D) e
`docs/design/PSYCHOANALYTIC_SYSTEM_MAP.md` (sistema total: 4 planos, 40 linhas,
módulos fora do mesh e interfaces neuro/brain).

- `omnimind-native`: runtime, serviços, contratos, DBs, Parquet.
- `Doxihewu-OmniMind-Kernel`: engines/kernel e módulo; referência de cálculo.
- `omni_worker` / `omnimind-kilombo`: **referência de código e operação**.
  Não são dependência de runtime do nativo; não copiar dados/baseline de
  outra máquina.
- HF: upstream de consulta/restore. O banco público de referência é
  `omnimind-dodecatiad-v3-evidence` (sem dependências de repositórios privados em runtime).

## 8. Regras para agentes

Princípios públicos de engenharia e contribuição:

- Não misturar sistemas: o código de referência (kilombo) serve para saber o que
  faz e como converte; não para trazer Qdrant/DBs de outra máquina.
- Não declarar operational sem fonte real; `degraded` com motivo é correto.
- Toda ausência deve virar implementação ou `not_localized` explícito.
- Nunca commitar/pushar com decisão do operador — consulte `CONTRIBUTING.md`.
- Trate a política de segurança em `SECURITY.md` e o processo de contribuição em
  `CONTRIBUTING.md`; o índice de documentação e o mapa do repositório estão em
  `docs/README.md`.

## 9. Camadas adicionais, segurança e página pública

- **Barramento & Fenomenologia**: `crates/omnimind-bus` (SQLite WAL `bus.sqlite`), `crates/omnimind-phenomenology` (qualia dendrítica Poirazi–Koch, campo simbólico lacaniano, `MeaningMaker`, ignição GWT e `DreamObserver`), além do port científico `dlport` (`P1`–`P7`) e mediação Dunker (`crates/omnimind-affect/src/dunker.rs`).
- **IIT 4.0 empírico (CPU-only)**: `scripts/iit4_mesh_offline.py` (`pyphi.estimate.estimate_substrate`, `substrate.complexes`, `phi_posterior` e telemetria de custo).
- **Governança & Apresentação**: [SECURITY.md](SECURITY.md), [CITATION.cff](CITATION.cff), [.github/FUNDING.yml](.github/FUNDING.yml) e página estática [docs/index.html](docs/index.html) (deploy via `.github/workflows/pages.yml` sem commits de heartbeat no histórico).
