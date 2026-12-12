# Integração Doxihewu-OmniMind-Kernel → omniimind-native

Data: 2026-12-12 (UTC)
Escopo: clonar, estudar, compilar, subir e recuperar backups dos dois repositórios;
validar a ponte ternária entre o kernel e o gêmeo nativo.

> Nota: `docs/OPERATIONAL_FLOW_BENCHMARK.md` já estava modificado no working tree
> antes desta sessão. Não foi tocado.

---

## 1. Repositórios e commits estudados

| Repo | HEAD | Data | Observação |
|------|------|------|-----------|
| `fahbrain-omnimind/omnimind-native` (privado) | `d577ee5` | 2026-12-10 05:27 UTC | fix(security) NOSONAR no health probe loopback |
| `fahbrain-omnimind/Doxihewu-OmniMind-Kernel` (público) | `3c8a133` | 2026-12-12 03:30 -0300 | chore(telemetry) sync diário de `kernel_lifetime.json` |

Os 4 commits mais recentes do kernel são sincronizações diárias de telemetria
(`chore(telemetry)`), não mudam código. Conforme instrução, foram ignorados;
os commits técnicos relevantes são:

### omnimind-native (últimos técnicos)
- `faba3e1` feat(backup): supervisor privado de 30 min, restore, HF auth, path safety.
- `5c0e747` feat(mcp): MCP read-only de hipergrafo público.
- `b280408` feat(erika): status/audit read-only e correções de NPZ.
- `6d78960` fix(security): centralizar `/tmp/data`, remover endpoint custom de hf_auth, pinar deps de CI.
- `0faebd9` fix(ci): pinar rust-toolchain após commit ruim 1.120.0.
- `d577ee5` chore(security): NOSONAR no probe loopback.

### Doxihewu-OmniMind-Kernel (últimos técnicos)
- `307f1db` feat(kernel_compute): funções neutrosofícas três-região/filtração, blend C1 phi_hnos, guarda NaN/Inf em sigma (54 testes).
- `a742705` feat(observatory): mandala Dodecatiad D13/D15, médias diárias e sync automático.
- `75cceb3` chore(kernel): sanitizar e sincronizar 7 crates evoluidos (Apache-2.0) + CHANGELOG.
- `5864fe8` / `daa1b23` test: unit tests de freud10d/langue e de HopfBifurcationMonitor/PsychoanalyticLIF.
- `9e2479e` fix(langue): hyphen em prefixo_classe, timestamps ISO-8601, sha256[:16], db_path, CREATE audit log.

---

## 2. O que significa "incorporar" aqui

Dois domínios complementares:

- **Kernel** (`Doxihewu-OmniMind-Kernel`): engines triad (`kernel_compute`,
  `somatic_daemon`, `sovereign_daemon`), `freud10d`, `sovereign_kuramoto`,
  módulo `sovereign_module` (procfs `/proc/omnimind/*`), monitor eBPF.
- **Native** (`omnimind-native`): ternário/setternário/bayesiano, workspace
  OMNIHOT1 (`/dev/shm`), `omnimind-shadow` com o bridge `kernel_ternary`.

O ponto de colagem é o contrato proc do kernel:

```
escrita: /proc/omnimind/ternary          -> "280\n" ou "1 0 1 1 0 1\n" (6 trits, LSB first)
leitura: /proc/omnimind/ternary_state    -> {"tryte_6_value":280,"seq":1,"writes":1}
```

O `omnimind-shadow` escreve o `packed_tryte` do `ShadowVerdict`, lê o estado
de volta e compara valor/`seq`/`writes`; falha de readback é não fatal
(`ok=0` na tabela `kernel_ternary_sync`, tick continua). Isso é a incorporação:
o kernel fornece o registro/estado; o gêmeo nativo consome e audita.

No host i5 ou em guest QEMU com o módulo, os caminhos padrão `/proc/omnimind/*`
são usados (`OMNIMIND_KERNEL_TERNARY=native|local|vm`). Nesta container não há
headers do kernel (`/lib/modules/6.6.159+/build` ausente) nem permissão de
`insmod`, então o teste usa um shim userspace que implementa o mesmo contrato
(`scripts/omnimind_proc_shim.py`). O shim incrementa `seq`/`writes` a cada
escrita (inclusive recomposição do mesmo valor) e rejeita fora de `[-364,364]`.

Atenção (documentado no repo): o procfs DKMS (`sovereign_module`) e o chrdev
QEMU (`/dev/omnimind_ternary`, `qemu_kernel_module`) **não têm interseção de
ABI**; testar um não valida o outro.

---

## 3. Build e subida (executado)

### Ferramentas instaladas nesta container
- Rust 1.100.1 (rustup, stable) em `/root/.cargo/bin`.
- QEMU 8.2.2 (`qemu-system-x86`, `qemu-utils`), com accel `tcg` e `kvm`
  (sem `/dev/kvm`, então TCG).
- `busybox-static`, `cpio` disponíveis para o lab QEMU.

### omniimind-native
- `cargo build --release`: sucesso em 2m18s.
- Testes por crate (não `cargo test` cru, por causa do `extension-module`):
  - ternary 9, septenary 2, bayesian 22, consciousness 8, kernel-core 201,
    workspace-core 36, integration-loop 90, shadow 31.
  - **Total: 399 passed, 0 failed.**
- Binário `target/release/omnimind-gemelo-daemon` gerado.

### Doxihewu-OmniMind-Kernel
- 5 crates compilados em release:
  - `libomnimind_kernel_compute.so`
  - `libomnimind_freud10d.so`
  - `libomnimind_sovereign_kuramoto.so`
  - `omnimind-somatic-daemon`
  - `omnimind-sovereign-daemon`
- Verificação funcional (Python 3.13, bindings recompilados com `PYO3_PYTHON`):
  - `compute_maat_balance(0.5,0.6,0.7) = 0.85`
  - `Freud10DApparatus(128).forward` → resultado e estado de 10 dims
  - Kuramoto/LIF/Hopf executaram (R≈0.0752, LIF threshold -60.5, regime fixed_point)
    (`sovereign_kuramoto` usou o fallback Python do pacote, tier=python).
- Daemons subidos com `PROJECT_ROOT` temporário:
  - somatic: estado JSON, runtime JSON, SQLite e log.
  - sovereign: estado JSON, SQLite, nutrient preservado no shutdown.
  - `PRAGMA integrity_check` = ok nos SQLite gerados.

### Ponte kernel ↔ nativa (o coração da incorporação)
`scripts/integrate_doxitheu_kernel.sh` (com `scripts/omnimind_proc_shim.py`):

```
tick=1 ... kernel=ok seq=Some(1)
tick=2 ... kernel=ok seq=Some(2)
tick=3 ... kernel=ok seq=Some(3)
tick=4 ... kernel=ok seq=Some(4)
tick=5 ... kernel=ok seq=Some(5)
linhas kernel_ternary_sync com ok=1: 5
kernel daemons: JSON + SQLite OK
INTEGRAÇÃO OK
```

O shim valida decimal, 6 trits LSB-first, rejeição fora de faixa e incremento
de `seq`/`writes` em reescritas do mesmo valor. O primeiro tick pode perder a
corrida leitura-escrita do shim userspace; o script faz um tick de aquecimento
descartado para isso. O módulo de kernel real não tem essa latência.

---

## 4. Backup recuperado

Fonte: `/content/drive/MyDrive/omnimind_native_backups`.

- Run mais recente válido: `20261210T190225Z-7df4a656`
- Manifesto: 731 arquivos, 377.914.018 bytes, status `valid`.
- Dry-run: verificou marcador, manifesto, hashes e árvore (ok).
- Restauração real para `/tmp/omnimind/restore-check`: 732 arquivos (731 +
  `_RESTORE_REPORT.json`), 363M.
- Segundo run válido `20261210T183225Z-e4d04c04` (730 arquivos,
  375.769.637 bytes) também restaurado para `/tmp/omnimind/restore-check-prev`
  (731 arquivos, 361M), com os 4 SQLite em `integrity_check=ok`.
- 4 SQLite restaurados com `integrity_check=ok`:
  - `native_dbs/000000_machine_ternary.sqlite`
  - `native_dbs/000001_sovereign_gemelo_runtime.sqlite`
  - `erika_live_dbs/000002_machine.sqlite`
  - `erika_live_dbs/000003_sovereign_gemelo_runtime.sqlite`
- Tabelas presentes: `_migrations`, `machine_ternary_state`, `gemelo_snapshots`,
  `kernel_ternary_sync`, `shadow_telemetry` — ou seja, o backup inclui o schema
  da ponte ternária.

O backup é de runtime/bancos/relatórios, não de código-fonte; fonte fica no Git.

---

## 5. Requisitos para dev/migração

- Rust 1.100.1 (stable; docs falam 1.75+, mas edition2024 exige ≥1.85 e o CI
  pinou toolchain após o mau 1.120.0).
- Python 3.13+ (aqui 3.13/3.14), PyO3 0.29, maturin;
  `PYO3_USE_ABI3_FORWARD_COMPATIBILITY=1` para 3.13/3.14.
- Build: `build-essential clang lld pkg-config libssl-dev`, `sqlite3`, `cpio`.
- QEMU 8.0+ (`qemu-system-x86`, não `qemu-system-x86_64`); sem KVM → TCG:
  `-accel tcg,thread=multi,tb-size=256 -cpu max -smp 2 -m 512`.
- Módulo `.ko`: `linux-headers-$(uname -r)` + DKMS/`insmod` como root, no i5 ou
  guest com `CONFIG_RUST=y`. **Não possível aqui**: headers ausentes e sem
  capacidade de carregar módulo.
- eBPF: nightly 2026-03-18, `bpfel-unknown-none`, kernel ≥5.5 com BTF, root.
- Modelo 27B (Erika/Qwen3.5 Q4_K_M, ~16,81 GB) + `llama-server`; não estava
  presente nesta container (nenhum `.gguf`, nenhum `llama-server`). Disco livre:
  220G. HF token configurado (600).
- Segredos: `/content/load_secrets.sh` com 11 variáveis (GH, GitLab, HF,
  NVIDIA, OpenRouter, Tailscale, Daytona, Sonar). Permissão aplicada: **600**;
  `~/.config/gh/hosts.yml` e `~/.cache/huggingface/token` também 600.

---

## 6. Como reproduzir

```bash
cd /content/omnimind-native
./scripts/integrate_doxitheu_kernel.sh          # build + shim + 5 ticks + SQLite
WITH_DAEMONS=1 ./scripts/integrate_doxitheu_kernel.sh   # + daemons do kernel
```

Variáveis: `NATIVE`, `KERNEL`, `WORK`, `SKIP_BUILD=1` (só confere artefatos),
`WITH_DAEMONS=1`.

O script limpa `WORK/shim` e `WORK/project` a cada execução, sobe o shim, faz
um tick de aquecimento descartado, roda 5 ticks e exige `kernel=ok` e pelo
menos uma linha `ok=1` no SQLite. Testes de sintaxe: `bash -n` e `py_compile` OK.

---

## 7. Limitações e próximos passos

1. **`.ko` não compilado/carregado** aqui (sem headers do kernel 6.6.159+ e sem
   `insmod`). Build no i5 ou em guest QEMU com headers e `CONFIG_RUST=y`; depois
   usar `/proc/omnimind/*` direto (sem shim).
2. **Lab QEMU completo não rodado**: `scripts/qemu_ternary_lab.sh` espera
   `/boot/vmlinuz-6.8.0-155-generic` + headers correspondentes e o `.ko`;
   nenhum dos dois existe neste container. O QEMU está instalado e a receita TCG
   está documentada; o boot real falta o kernel/guest preparado.
3. **eBPF** não compilado (nightly/BTF/root).
4. **Erika 27B / GGUF / llama-server** não presentes; integração como modelo
   local do Hermes não foi configurada (evitei alterar o modelo desta sessão).
   Se quiser, posso baixar o GGUF (~16,8 GB) e subir `llama-server`, mas isso
   exige sua confirmação e espaço/energia.
5. Nada foi commitado ou enviado ao remoto. Os dois arquivos novos estão
   untracked em `omnimind-native`; `docs/OPERATIONAL_FLOW_BENCHMARK.md` já
   trazia modificação local pré-existente. Se quiser, faço commit (sem push)
   ou abro PR.