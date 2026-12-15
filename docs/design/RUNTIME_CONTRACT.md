# Contrato do runtime VM — módulos Rust como serviços completos

Objetivo: cada crate Rust do `omnimind-native` vira um **serviço de verdade**
na VM (processo + DB + métricas + status + testes), não uma lib solta nem um
stub. A inferência/LLM fica por último; o núcleo é o loop/workspace/kernel.

## 1. Forma do serviço

- Binário: `crates/<crate>/src/bin/omnimind-<modulo>-service.rs`
  (autobin; não editar o `Cargo.toml` raiz).
- CLI mínima:
  - `--ticks N` (0 = infinito), `--interval-ms MS`, `--state-dir PATH`
  - `--once` (um tick e sai)
  - `--status` (imprime JSON de status e sai, sem escrever)
- Estado em `/tmp/omnimind/run/<servico>/`:
  - `state.sqlite` (WAL, `synchronous=NORMAL`)
  - `metrics.json` (atômico: `.tmp` + rename)
  - logs em stdout/stderr (supervisor redireciona)
- Sinais: SIGTERM/SIGINT encerram graciosamente, gravam métricas finais e
  saem com código 0.

## 2. Métricas (schema mínimo)

`metrics.json`:

```json
{
  "service": "omnimind-<modulo>-service",
  "status": "operational|degraded|simulated",
  "pid": 123,
  "started_at": 0.0,
  "updated_at": 0.0,
  "build": "<git-sha>",
  "state_dir": "...",
  "db_path": "...",
  "cycles_total": 0,
  "cycles_ok": 0,
  "cycles_failed": 0,
  "last_cycle": 0,
  "last_success": true,
  "last_error": null,
  "domain": {}
}
```

- `status=operational` só com dados reais do módulo; `degraded` quando falta
  dependência; `simulated` só para shim/fixture **explicitamente rotulado**.
- `domain` carrega as métricas específicas do módulo (phi, sigma, rank,
  ocupação, etc.), com unidades e origem.
- Proibido inventar valor: campo indisponível vira `null` + `reason`.

## 3. Banco

- `state.sqlite` com, no mínimo:
  - `service_runs (run_id TEXT PRIMARY KEY, started_at REAL, ended_at REAL, status TEXT, build TEXT)`
  - `service_metrics (ts REAL, cycle INTEGER, key TEXT, value REAL, text_value TEXT)`
  - tabelas de domínio do módulo (ex.: `loop_cycles`, `workspace_snapshots`,
    `engine_metrics`), com migrações idempotentes.
- Toda escrita de ciclo grava uma linha; `--status` lê sem escrever.
- Retenção: manter tudo; poda opcional por `--keep N` no futuro.

## 4. Testes e aceitação

- `cargo build --release -p <crate> --bin <servico>` exit 0.
- `cargo test -p <crate>` exit 0 (testes existentes + novos).
- Smoke real: rodar `--ticks 3 --interval-ms 50`, verificar:
  - 3 linhas em `service_metrics`/tabela de domínio;
  - `metrics.json` com `cycles_total=3`, `status` coerente;
  - `--status` exit 0 e JSON válido sem escrever;
  - SIGTERM no modo infinito encerra com 0.
- Nada de mock/stub no caminho principal; se a fonte não existe, `degraded`
  com motivo explícito.
- Evidência a devolver: comandos, exit codes, contagem de testes, contagem de
  linhas no DB, amostra do `metrics.json`, arquivos alterados.

## 5. Isolamento de trabalho

- Cada agente edita **somente** o(s) crate(s) que possui e `runtime/`/`docs/`
  quando for o dono.
- `CARGO_TARGET_DIR=/tmp/omnimind/target-<agente>` para não disputar lock.
- Não commitar, não push, não reiniciar serviços de outros.
- Se precisar de dependência nova, adicionar apenas no `Cargo.toml` do crate
  possuído; avisar o orquestrador.

## 6. Fora do escopo desta onda

- Inferência/LLM (Erika/GGUF) fica para a última onda.
- Kernel-space (`/proc/omnimind`, `.ko`, eBPF) não roda neste container:
  fica documentado como QEMU guest / i5, com status `simulated` explícito.
- Nada de UI/aparência.

## 7. VM, QEMU e Colab (limites conhecidos)

- A VM tem GPU L4; é o ambiente de implementação e execução dos serviços
  user-space. O i5 é só pesquisa/kernel (sem GPU).
- Container: sem systemd (PID1 docker-init), sem CAP_SYS_MODULE, sem headers
  do kernel em execução, sem `/dev/kvm`.
- QEMU 8.2.2 com TCG funciona (receita em `docs/QEMU_TCG_NO_KVM.md`); serve
  para guest com `.ko`/eBPF, não para acelerar a VM.
- Colab: sem virt aninhada, sem Docker, systemd não é PID1, sem `/dev/kvm`;
  módulo de kernel não carrega. Saídas possíveis: QEMU TCG guest ou i5.
- O supervisor é script (start/stop/status/restart/logs) porque systemd não
  existe; nada de `systemctl`.

## 8. Divisão de posse (onda 1)

| Agente | Crates/módulos | Serviço |
|---|---|---|
| A | `omnimind-integration-loop` | loop contínuo + DB + métricas |
| B | `omnimind-workspace-core`, `omnimind-shm` | workspace/OMNIHOT1 + DB + métricas |
| C | `omnimind-kernel-core` | engines (Freud/dodecatiad/etc.) + DB + métricas |
| D | `runtime/`, `scripts/`, `docs/` | supervisor + manifesto + métricas agregadas + docs VM/QEMU/Colab |

Onda 2 (depois de A–D verdes): `omnimind-shadow`, `omnimind-ternary`,
`omnimind-septenary`, `omnimind-vector`, `omnimind-admissibility`,
`omnimind-bayesian`, `omnimind-consciousness`, `omnimind-iit`,
`omnimind-affect`, `omnimind-py`.