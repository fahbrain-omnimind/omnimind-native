# COMECE AQUI — OmniMind Native (passo a passo)

> **Política do i5:** o i5 é apenas referência de estudo/código. Não valide
> este runtime contra o i5, não importe bancos/baseline dele. A máquina de
> registro é esta VM (ou guest QEMU preparado). Ver `docs/design/I5_POLICY.md`.

> Guia rápido construído a partir das dificuldades **reais** encontradas na instalação
> em VM Google Colab (2026-12-08). Leia antes de qualquer build.
> Documentos complementares: `ARCHITECTURE.md`, `DEPLOYMENT.md`, `QEMU_KERNEL_MODULE.md`.

## 0. Pré-requisitos por ambiente

| Ambiente | Necessário | Observação |
|----------|-----------|------------|
| **Google Colab** | rustup, python3-dev, maturin | `cargo` NÃO vem no PATH após rustup (ver §1) |
| **Linux local** | `build-essential clang lld pkg-config libssl-dev` | `sudo apt-get install` |
| **i5 bare metal** | + `linux-headers-$(uname -r)` | só se for buildar módulo de kernel |
| **QEMU test** | `qemu-system-x86 qemu-utils` (Ubuntu!) | nome do pacote NÃO é `qemu-system-x86_64` |

## 1. Instalar Rust (Colab / sem rustup no PATH)

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
source ~/.cargo/env          # ← OBRIGATÓRIO: cargo só existe depois disso
cargo --version
```

**Armadilha:** sem `source ~/.cargo/env` todo `cargo`/`make` falha com
`cargo: command not found`. Se o `make` do kernel module falhar igual,
é a mesma causa — `make` não herda o PATH do shell interativo.

## 2. Clone e build do workspace (Rust)

```bash
git clone https://github.com/fahbrain-omnimind/omnimind-native   # repo privado: precisa `gh auth login`
cd omnimind-native
source ~/.cargo/env
export PYO3_USE_ABI3_FORWARD_COMPATIBILITY=1   # exige Python ≥3.13 / PyO3 recente
cargo build --release                          # ~6–7 min no Colab
```

Binários gerados (exemplos): `target/release/omnimind-freud10d-loader`,
`target/release/omnimind-gemelo-daemon`. A maioria dos crates é **biblioteca**.

## 3. Testes — NÃO use `cargo test` cru

```bash
# ERRADO (falha no link do omnimind-py: extension-module não linka libpython):
cargo test

# CERTO — testa crate a crate:
source ~/.cargo/env && export PYO3_USE_ABI3_FORWARD_COMPATIBILITY=1
cargo test -p omnimind-ternary
cargo test -p omnimind-septenary
cargo test -p omnimind-bayesian
cargo test -p omnimind-consciousness
cargo test -p omnimind-kernel-core
cargo test -p omnimind-workspace-core
cargo test -p omnimind-integration-loop
```

Status em 2026-12-08 (Colab, rustc 1.100.1): **todos os 7 crates acima passam**
(9+2+22+8+150+20+20 testes). `omnimind-py` é testado via Python (§4).

## 4. Bindings Python (PyO3)

```bash
source ~/.cargo/env
export PYO3_USE_ABI3_FORWARD_COMPATIBILITY=1
uv pip install --python /content/venvs/omnimind/bin/python maturin
cd crates/omnimind-py
VIRTUAL_ENV=/content/venvs/omnimind /content/venvs/omnimind/bin/maturin develop --release
# Alternativa via wheel:
# maturin build --release && uv pip install --python /content/venvs/omnimind/bin/python ../../target/wheels/omnimind_native-*.whl

# Verificação:
python3 -c "
import omnimind_native as om
assert om.kleene_and([1,0,-1],[1,1,-1]) == [1,0,-1]
assert om.tryte_to_int(om.tryte_from_int(42)) == 42
print('omnimind_native OK')"
```

**Armadilhas:**
- `maturin develop` exige venv/conda (`Couldn't find a virtualenv`) → use `maturin build` + `pip install`.
- Sem `PYO3_USE_ABI3_FORWARD_COMPATIBILITY=1`, o PyO3 recusa Python 3.13/3.14.

## 5. Módulo de kernel (`qemu_kernel_module`) — modo dual (i5 bare metal ↔ VM/Colab)

**Contexto:** este módulo integra a tríade ternária ao kernel e nasce do host i5 (Linux), onde
roda como parte do sistema real. O modo **dual** é intencional: (a) host físico com kernel e
headers correspondentes compila e carrega o módulo; (b) VM/Colab valida usuário/kernel somente
se tiver headers exatos e kernel habilitado para Rust.

Limitações observadas nesta VM (2026-12-09), sem alterar o projeto:

1. `linux-kernel-module = 0.6` não está publicado no crates.io; na VM, `cargo check`
   falha na resolução da dependência. No host i5 o fluxo de build do módulo usa o toolchain
   Rust-for-Linux/Kbuild próprio (repo público Doxihewu e PORTING_LOG.md).
2. Cargo, isolado, **não produz um `.ko`**: módulo Linux precisa de Kbuild
   (`KDIR ?= /lib/modules/$(uname -r)/build`, `default: $(MAKE) -C $(KDIR) M=$$PWD`).
3. Colab não expõe headers de `6.6.159+` nos repositórios apt, então o teste de módulo aqui
   fica restrito à lógica de usuário (crates ternary/workspace/shm) ou a um guest QEMU com
   kernel Rust-enabled; não confundir isso com "módulo inválido" — no i5 ele opera.
4. A presença das funções kernel/QEMU é mantida (dual mode); nada foi removido do código.

**Recomendação:** para buildar/carregar o módulo use um guest QEMU preparado
(Linux + headers). O i5 é apenas referência de estudo, não alvo de validação
deste runtime.
QEMU com kernel `CONFIG_RUST=y` e toolchain Rust-for-Linux; na VM use os crates de usuário
para testes. Ver `QEMU_KERNEL_MODULE.md` e `PORTING_LOG.md` (fase 3) para o fluxo original.

## 6. QEMU (para testar o módulo — no host i5 ou guest preparado)

**Sem KVM nesta VM:** `/dev/kvm` não existe; use TCG, que é o acelerador padrão
(`-accel tcg,thread=multi,tb-size=256 -cpu max`). Receita de boot verificada em
2026-12-09 (kernel 6.6.134 sob TCG, 2 vCPUs) em `docs/design/QEMU_TCG_NO_KVM.md`.

```bash
sudo apt-get install -y qemu-system-x86 qemu-utils   # pacote correto no Ubuntu/Colab
cd qemu_kernel_module
# No i5/guest com headers correspondentes:
make kernel-module
# QEMU: seguir QEMU_KERNEL_MODULE.md §QEMU Testing (kernel guest + ivshmem OMNIHOT1).
```

## 7. Mapa rápido dos crates

| Crate | Tipo | O que faz |
|-------|------|-----------|
| `omnimind-ternary` | lib | Trit/tryte (Kleene), membrana, síndrome Hamming |
| `omnimind-septenary` | lib | Navegador 3+4=7 |
| `omnimind-bayesian` | lib | ELBO, Laplace, Granger, Φ* |
| `omnimind-consciousness` | lib | Métricas Φ, workspace core |
| `omnimind-kernel-core` | lib + bins | TranscendentKernel (topologia, térmico, transatlântico) |
| `omnimind-workspace-core` | lib | SharedWorkspace (OMNIHOT1), pipeline Φ |
| `omnimind-integration-loop` | lib | Loop de integração 7 módulos, federação, Hopf/LIF |
| `omnimind-shm` | lib | Protocolo OMNIHOT1 (`/dev/shm/omnimind_consciousness`) |
| `omnimind-py` | cdylib | Bindings Python (`omnimind_native`) |
| `qemu_kernel_module` | .ko | Módulo Linux (excluído do workspace; dual mode — ver §5) |

## 8. Relacionamento com Doxihewu-OmniMind-Kernel

Os dois projetos se complementam:
- **Doxihewu-OmniMind-Kernel** (público) = triada kernel_compute/somatic/sovereign + freud10d + kuramoto + módulo procfs (`/proc/omnimind`) + eBPF monitor. Quickstart: `python3 colab_public_base_triad.py`.
- **omnimind-native** (privado) = trindade ternária/septenary/bayesian + workspace OMNIHOT1 + integration loop + módulo QEMU (`/dev/omnimind_ternary`).

## 9. Ambiente já preparado nesta VM (2026-12-08)

- Rust 1.100.1 (rustup), maturin 1.16, clang/lld/llvm, sqlite3, valgrind, gdb, jq
- `gh` logado (fahbrain-omnimind), `hf` logado (fabricioslv, 140 datasets)
- QEMU 8.x instalado, sem headers do kernel Colab
- Relatórios i5: `/content/estudos/relatorios_i5/`

## 10. Ponte ternária kernel ↔ gêmeo (nova)

O crate `omnimind-shadow` agora tem um bridge **opt-in** que escreve o
`packed_tryte` do `ShadowVerdict` no shim `/proc/omnimind/ternary` e valida o
readback em `/proc/omnimind/ternary_state`. Guia completo:
`docs/design/KERNEL_TERNARY_BRIDGE.md`; exemplos: `configs/kernel_ternary/*.env.example`.

- **Desligada por padrão** — sem env/flag o daemon nunca toca os proc files.
- Ligar: `OMNIMIND_KERNEL_TERNARY=vm` (ou `local`/`native`), ou
  `--kernel-ternary off|local|vm|native` na CLI do `omnimind-gemelo-daemon`.
- Falha de readback é não-fatal: vira `ok=0` na tabela `kernel_ternary_sync`
  e `kernel=FAIL ...` na saída do tick; o ciclo termina normalmente.
- Testes: `cargo test -p omnimind-shadow` (28 testes, todos passando em
  2026-12-09, rustc 1.100.1).

## 11. Servidor Erika de controle (kernel + daemon + máquina ternária)

`server/erika_server.py` (FastAPI) é a camada de controle: orquestra o daemon
Rust, o shim ternário do kernel (`/proc/omnimind/ternary*` ou shim simulado
em `/tmp/omnimind/omnimind/ternary*`) e o modelo de máquina ternária (trits
`-1/0/+1` com Kleene). Não é servidor de inferência GGUF — o modelo Erika 27B
qwen35 Q4_K_M roda upstream via `ERIKA_UPSTREAM_URL` (`:8098`).

- Guia: `docs/design/ERIKA_SERVER_INTEGRATION.md`; análise de capacidade/métodos do
  Erika no `omni_worker`: `docs/design/ERIKA_GGUF_ANALYSIS.md` (sem copiar código Python
  e sem crate Rust no `omni_worker`).
- Principais rotas: `/daemon/tick`, `/kernel/ternary` (write com readback),
  `/production/state`, `/machine/ternary`, `/erika/activations`,
  `/erika/affect`, `/erika/motor`, `/knowledge/catalog`, `/knowledge/schema`,
  `/knowledge/search`, `/knowledge/cross`, `/health`, `/v1/models`.
- Testes: `python3 -m pytest -q tests/test_erika_server.py` (18 passed; 3
  deles knowledge; um end-to-end roda o daemon com ponte e convergência do
  readback).
- Knowledge search/cross read-only: `knowledge/` (DuckDB/httpfs para Parquet
  público, textos/arquivos/SQLite/Parquet local), CLI
  `scripts/erika_knowledge_search.py` e rotas `/knowledge/*`; 9 testes de
  lanes/política/CLI + 3 de endpoint. Guia: `docs/design/KNOWLEDGE_SEARCH.md`;
  smoke HF: `scripts/smoke_knowledge_hf.sh`. É lexical/read-only, sem
  vector DB/semântica; hardening (auth/rate) e integração profunda continuam
  pendentes.
- O control plane foi reiniciado com `ERIKA_CTX_SIZE=65536` e shim simulado
  (`/tmp/omnimind/omnimind/ternary*`); `/v1/models` reporta 65536. A
  auditoria de runtime agora checa catalog e local search read-only.

## 12. Base kernel/sistema: auditoria, bancos e bugs

Foco atual antes do cérebro LLM: shim C, bridge, daemon, SQLite e lab QEMU.

- Guia/regression: `docs/KERNEL_SYSTEM_AUDIT.md`.
- Auditoria read-only (integrity, user_version, tabelas/colunas, últimas sincs,
  proc/shim, daemon/.ko): `python3 scripts/audit_kernel_system.py --json ...`
  (exit 0 sem FAIL; WARN não bloqueia).
- `kernel_ternary_sync` ganhou índices em `recorded_at`/`cycle`/`ok` e
  `PRAGMA user_version = 1`; `machine_ternary_state` também ganhou versão/índice.
- Bug corrigido no C: conversão para trits balanceados estava errada em negativos
  (−1 → 728, −364 → 365); agora correta. Lab QEMU valida 364/−364/0/−1, trits
  negativos e rejeição de entradas inválidas sem alterar seq/estado.
- `/production/state` corrige leitura de `shadow_telemetry.ts_utc` (antes
  `recorded_at`, inexistente); escrita em trits valida faixa; métrica ausente
  é UNKNOWN (0), nunca POSITIVO; eixos não aplicáveis sem GPU são excluídos.
- Bancos com `_migrations(version,name,applied_at)` + `user_version = MAX`
  nos dois DBs; auditor valida a versão. Nova mudança de schema = nova entrada
  em `GemeloStorage::MIGRATIONS` (Rust) ou `MIGRATIONS` (Python), nunca editar
  migração aplicada.
- Supervisor **dual-mode** (`docs/design/SUPERVISOR_DUAL_MODE.md`): i5 bare metal com
  systemd (unidades + `install-systemd`) e VM/Colab em loop (processos,
  health, backoff, circuit breaker, auditoria). Kernel ternário mantém dual:
  `proc` (readback real) vs `simulated` (echo explícito), com `auto` caindo para
  simulado quando não houver `/proc` e `--kernel-mode proc` falhando se
  obrigado. Teste de demo: loop + simulated ok (280→280, `simulated`),
  `once` sem órfãos.
- MCP read-only (`mcp/omnimind_state_mcp.py`, `docs/design/MCP_STATE_READONLY.md`):
  kernel/SQLite/GGUF/NPZ sem escrita; SQLite em `mode=ro` com whitelist de
  statements; NPZ só resumo. 8 testes. Modelo real: qwen35, 65 camadas,
  5120/17408, 24/4, rope 64, ctx 262144, ~27.321B params, 16,81 GB Q4_K_M.
  Com allowlist de caminhos e caps (1000 linhas/50 NPZ/512MB).
- Supervisor hardening: PID `gemelo-daemon`/`erika-server` consistentes,
  restart só do serviço doente e `run` systemd em loop. 3 testes novos
  (38 no conjunto explícito).
- Builder de steering (`scripts/build_steer_matrix.py`, 4 testes): formato
  12B + n_layers×hidden_dim f32; upstream 464D → 5120 é experimental e exige
  `--allow-experimental-upstream` (ver `docs/design/STEER_MATRIX.md`).
- Exportador nativo MPS→NPZ (`omnimind-mps-export`): paridade vs Python em
  64×5120 (max diff 0.0013), NPZ `vectors` (64,5120) f16; launcher GPU 27B
  (`scripts/run_erika_27b.sh`) smoke validado. **Extração completa/port do
  servidor Python→nativo continua smoke/pendente** — ver
  `docs/TECHNICAL_MANUAL_SERVICES.md` e `docs/design/PYTHON_NATIVE_PORT.md`.
- Extração validada com `llama-server` + patch `cb_eval`: MPS/NPZ 64×5120
  (bloco 64 é MTP/nextn, fora do principal), métricas MPS no telemetry do
  servidor Erika. Ver `docs/design/ERIKA_27B_EXTRACTION.md`.
- Lab: `WITH_DAEMON=1 scripts/qemu_ternary_lab.sh full` exige edge OK e desliga
  o guest com `poweroff -f` (sem panic). O log do daemon in-guest ainda não é
  capturado (INFO não bloqueante); o caminho daemon→proc→SQLite é validado
  via servidor HTTP (`ok=1`).

## 13. Terminal, scrollback e interface (ALSA)

- Terminal/headless: tmux 3.4 (`/root/.tmux.conf`, `history-limit 100000`,
  mouse/vi), screen 4.09 (`defscrollback 10000`), less 590. Capture:
  `tmux capture-pane -p -S -2000`, `screen -X hardcopy -h ...`, `tee`/`script`.
  Guia: `docs/TERMINAL_SCROLLBACK.md`. O cliente/TUI real não foi confirmado
  (headless/`DISPLAY` unset); use sessão tmux/screen externa ou redirect de log.
- ALSA: relatado erro `cannot get card index 0` após respostas. Neste VM não
  há `/dev/snd` nem pipewire/pulseaudio, e não há logs do erro; servidor/LLM
  não usam áudio. Provável cliente/TUI/plug-in; runtime audit 15 OK / 1 WARN
  (ALSA headless) / 0 FAIL. Mitigações (desativar áudio no cliente, backend
  dummy/null, `--device /dev/snd` só se houver áudio real) e o que enviar
  (stderr completo, versão, `ps`/`pstree`, `env`): 
  `docs/design/` (diagnósticos ALSA internos arquivados). Não confirmado/fixado aqui.

## 14. Runtime VM 2026-12-12 — serviços, supervisor e malha

- **14 serviços completos**: `omnimind-integration-loop-service`,
  `omnimind-workspace-service`, `omnimind-kernel-core-service`,
  `omnimind-mesh-service`, `omnimind-ternary-service`,
  `omnimind-septenary-service`, `omnimind-vector-service`,
  `omnimind-admissibility-service`, `omnimind-shm-service`,
  `omnimind-affect-service`, `omnimind-bayesian-service`,
  `omnimind-consciousness-service`, `omnimind-iit-service`,
  `omnimind-shadow-service`.
- Dodecatíade na malha: 12 casas publicadas como `dodeca.*` no
  SharedWorkspace/frame OMNIHOT1, junto de `mesh.464d` (z_464 real do mesh),
  host e workspace (15 módulos).
- Federação Dodecatíade grava JSON/JSONL/SQLite **e Parquet** por ciclo;
  malha 464D grava SQLite + Parquet. O caminho nativo é Parquet, **não Qdrant**.
- Supervisor na VM: `supervisord` (`/etc/supervisor/conf.d/omnimind.conf`);
  máquina real: systemd (`deploy/systemd`); fallback: script. Ver
  `docs/design/RUNTIME_DUAL_MODE.md` e `scripts/omnimind_dual_mode.sh`.
- Doctor de liveness: `scripts/omnimind_runtime_doctor.py` (PID, ciclos, DB
  crescendo, integridade, frame/malha, honestidade). Estado atual:
  `OVERALL operational`.
- `/proc/omnimind` ausente no container **não é degradação**: a função é
  suprida por `/proc` nativo (`mode=vm_native_proc`); kernel-space real fica
  para guest QEMU TCG ou máquina real futura (`docs/design/VM_REALITY_QEMU.md`).
- Dependências Python: `requirements.txt` (runtime) e `requirements-ci.txt`
  (CI), com numpy/pandas/pyarrow/duckdb/fastapi/uvicorn/httpx/pydantic/
  huggingface_hub/scipy.
- Mapa conceito→operador→dado bio/neuro→módulo: `docs/design/PSYCHOANALYTIC_NETWORK_MAP.md`
  (malha 464D) e `docs/design/PSYCHOANALYTIC_SYSTEM_MAP.md` (sistema total, 4 planos,
  40 linhas, módulos fora do mesh e interfaces neuro/brain).
- Documentos de referência: `README.md`, `docs/design/RUNTIME_CONTRACT.md`,
  `docs/design/RUNTIME_LIVENESS_TESTS.md`, `docs/design/RUNTIME_DODECATIAD_WORKSPACE.md`,
  `docs/design/RUNTIME_DODECATIAD_PARQUET.md`, `docs/design/RUNTIME_MESH.md`.

---

## 15. Onboarding Rápido do Zero (VM Limpa / Modo Standalone + Backup Privado HF)

Para subir o sistema completo do zero sem depender de memória de sessão anterior:

1. **Toolchains e Venvs**:
   ```bash
   # Rust
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
   source ~/.cargo/env
   export PYO3_USE_ABI3_FORWARD_COMPATIBILITY=1
   cargo build --release --workspace
   cargo test --workspace --exclude omnimind-py   # omnimind-py é cdylib PyO3

   # Python principal (3.13+) + dependências quânticas (sem pyphi 1.2.0)
   OMNI_PYTHON=$(command -v python3) bash scripts/omnimind_python_env.sh
   uv pip install --python /content/venvs/omnimind/bin/python qiskit==2.6.3 pyqpanda3==0.5.1

   # Python isolado para PyPhi 2.0 / IIT 4.0 (opcional para estudos offline)
   uv venv --python /usr/bin/python3 /content/venvs/pyphi
   uv pip install --python /content/venvs/pyphi/bin/python -r requirements-iit4.txt
   ```
2. **Variáveis de Ambiente Canônicas** (`/content/omnimind_env.sh`):
   ```bash
   export OMNIMIND_RUN_ROOT=/content/omnimind-native/data/run
   export OMNIMIND_COUPLE_SPIKING_BOUNDED=1
   export OMNI_SERVER_MPS_BIN=/content/omnimind-native/data/erika27b/mps.bin
   export OMNI_SERVER_STEER_BIN=/content/omnimind-native/runtime_config/steer_state.bin
   export ERIKA_UPSTREAM_URL=http://127.0.0.1:8098
   export ERIKA_HOST=127.0.0.1
   export ERIKA_PORT=8081
   export OMNI_PYTHON=/content/venvs/omnimind/bin/python
   export OMNIMIND_HF_BACKUP_REPO=<seu-usuario-hf>/omnimind-native-runtime-backups
   ```
3. **Restaurar Bancos Canônicos (incluindo `data/run/mesh/state.sqlite`) via HF Privado**:
   ```bash
   source /content/omnimind_env.sh
   /content/venvs/omnimind/bin/python scripts/omnimind_hf_backup.py --restore --dry-run
   /content/venvs/omnimind/bin/python scripts/omnimind_hf_backup.py --restore
   ```
4. **Compilar `llama.cpp` com CUDA e captura `omni_cb_eval` (`mps.bin`)**:
   ```bash
   git clone --depth=1 https://github.com/ggml-org/llama.cpp.git /content/llama.cpp
   git -C /content/llama.cpp apply /content/omnimind-native/patches/llama_cb_eval.patch
   cmake -S /content/llama.cpp -B /content/llama.cpp/build -DGGML_CUDA=ON -DLLAMA_BUILD_SERVER=ON -DCMAKE_BUILD_TYPE=Release
   cmake --build /content/llama.cpp/build --target llama-server -j"$(nproc)"
   ```
   O patch captura automaticamente tensores `l_out-` (Qwen/Gemma/Llama) e `nemotron_h_block_out-` (Nemotron-H) em `OMNI_SERVER_MPS_BIN`.
5. **Subir os 14 Daemons + `gemelo-daemon` + `erika_server` + Backup Contínuo**:
   ```bash
   source /content/omnimind_env.sh
   ./scripts/start_standalone_stack.sh
   # Observação: start_standalone_stack.sh inicia omnimind-shadow-service com --mode full-twin
   # (native_full_twin), mantendo todos os 14/14 serviços em status=operational.

   # Conferir saúde dos 14 serviços + gateway :8081
   for p in "$OMNIMIND_RUN_ROOT"/*/metrics.json; do
     python3 -c "import json; d=json.load(open('$p')); print('$p', d.get('status'), d.get('cycles_ok'), d.get('cycles_failed'))"
   done
   curl -s http://127.0.0.1:8081/health

   # Loop de backup verificado em .tar.gz (retenção 2–3 backups até 10 GiB)
   setsid nohup /content/venvs/omnimind/bin/python scripts/omnimind_hf_backup.py --loop --interval-seconds 1800 </dev/null >/tmp/omnimind/logs/hf_backup_loop.log 2>&1 &
   ```
6. **Contrato de Agentes e MCPs**: ver [AGENTS.md](AGENTS.md) e [.mcp.json](.mcp.json).
