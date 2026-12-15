# Runtime do Integration Loop (`omnimind-integration-loop-service`)

Serviço de onda 1 do contrato [`docs/RUNTIME_CONTRACT.md`](RUNTIME_CONTRACT.md):
processo próprio, banco `state.sqlite` (WAL), `metrics.json` atômico,
`--status` somente leitura e encerramento gracioso em SIGTERM/SIGINT.

Crate: `crates/omnimind-integration-loop`
Binário: `omnimind-integration-loop-service`
(autobin em `src/bin/omnimind-integration-loop-service.rs`; a lógica vive em
`src/service.rs` e é testável in-process).

## 1. O que roda de verdade

Cada tick executa `IntegrationLoop::execute_cycle_sync(true)` acoplado a um
`omnimind_workspace_core::SharedWorkspace` real (`IntegrationLoop::
with_shared_workspace`), com:

- os 7 módulos do ciclo fechado (`executors::standard_specs`) + os dois órgãos
  OS injetados no workspace (`os_somatic_feedback`,
  `nonbinary_membrane_feedback`);
- leitura real de `/proc`/`/sys` (telemetria somática, Landauer/RAPL quando
  disponível, flow de processos, camada glial);
- Φ/Ψ/σ/ε/Ω/Γ/ζ determinísticos do `loop_engine`, dodecatiad + federated
  snapshot store (SQLite WAL + JSONL + parquet) **dentro do state-dir**;
- gravação de uma linha de ciclo e publicação de métricas.

Nada de fixture no caminho principal. Quando uma dependência do host não
existe (ex.: `/proc/omnimind` ausente, RAPL ilegível), o ciclo continua e o
efeito aparece como `degraded` com motivo explícito em `last_error` e
`domain.reason`; valores não medidos são `null` + `reason`, nunca inventados.

## 2. CLI

```
omnimind-integration-loop-service [OPÇÕES]

  --ticks N          número de ciclos (0 = infinito; padrão 0)
  --interval-ms MS   intervalo entre ciclos em ms (padrão 1000)
  --state-dir PATH   diretório de estado (padrão /tmp/omnimind/run/integration-loop)
  --embedding-dim N  dimensão latente (padrão 256)
  --once             roda um único ciclo e sai (equivale a --ticks 1)
  --status           imprime o status em JSON e sai, sem escrever nada
  -h, --help         ajuda
```

Códigos de saída:

| situação | código |
|---|---|
| execução completa / parada por SIGTERM/SIGINT | `0` |
| `--status` (mesmo com `status=degraded`) | `0` |
| uso inválido de CLI | `2` |
| erro fatal (I/O, SQLite) | `1` |

`--once` e `--ticks` são mutuamente exclusivos. `--status` só aceita
`--state-dir` (qualquer outra flag é erro de uso) e **não cria** diretório,
banco, `-wal`/`-shm` nem `metrics.json`.

## 3. Layout do estado

```
<state-dir>/
├── state.sqlite            # WAL, synchronous=NORMAL (contrato §3)
├── metrics.json            # atômico (.tmp + fsync + rename)
├── workspace/              # SharedWorkspace: phi cache, projetor, hot memory
├── loop/                   # IntegrationLoopConfig::state_dir
└── federation/             # dodecatiad_live.{json,jsonl,sqlite} + parquet/
```

O `FederationConfig` e o `WorkspaceConfig` são reescritos para dentro do
`--state-dir` — o serviço não escreve em `data/`, `/dev/shm` ou `/run` de
outros módulos.

## 4. Banco (`state.sqlite`)

Migrações idempotentes (`CREATE TABLE IF NOT EXISTS` + `ALTER TABLE` defensivo
para bancos legados). Tabelas:

| tabela | conteúdo |
|---|---|
| `service_runs` | `run_id TEXT PK, started_at REAL, ended_at REAL, status TEXT, build TEXT` |
| `service_metrics` | `ts REAL, cycle INTEGER, key TEXT, value REAL, text_value TEXT, run_id TEXT` — **uma linha por ciclo** (`key='cycle_summary'`, `value=phi`, `text_value` = eixos em JSON) |
| `loop_cycles` | linha completa do ciclo: φ, ψ, σ, ε, Ω, Γ, ζ, maat, duração, liberdade/ressonância digital, módulos, erros, OS telemetry JSON, standby, tamanho do workspace; `UNIQUE(run_id, cycle)` |
| `workspace_snapshots` | módulos/histórico/φ por ciclo |
| `engine_metrics` | métricas do `LoopCycleResult::complexity_metrics` (hNOS, unification touch, φ*, affect-28d, septenary, state estimate etc.) |
| `service_state` | chave/valor do runtime (`run_id`, `pid`, `cycles_total`, `last_status`, `last_metrics`) |

`service_metrics` tem exatamente uma linha por ciclo; `loop_cycles` também.
Reinícios não sobrescrevem ciclos antigos: a chave é `(run_id, cycle)`.
Ao final de cada execução o serviço faz `PRAGMA wal_checkpoint(TRUNCATE)`
para que `--status` leia em modo somente leitura sem criar `-shm`/`-wal`.

## 5. `metrics.json`

Schema exato do contrato §2 (15 chaves de topo):

```json
{
  "service": "omnimind-integration-loop-service",
  "status": "operational",
  "pid": 12345,
  "started_at": 1765000000.0,
  "updated_at": 1765000001.0,
  "build": "<git-sha>",
  "state_dir": "/tmp/omnimind/run/integration-loop",
  "db_path": "/tmp/omnimind/run/integration-loop/state.sqlite",
  "cycles_total": 3,
  "cycles_ok": 3,
  "cycles_failed": 0,
  "last_cycle": 3,
  "last_success": true,
  "last_error": null,
  "domain": { "...": "..." }
}
```

`build` vem de `OMNIMIND_BUILD_SHA`, injetado pelo `build.rs` a partir de
`git rev-parse --short=12 HEAD` (`unknown` fora de checkout git).

`domain` (amostra; cada métrica carrega `value`/`unit`/`source`, e
`value:null`+`reason` quando indisponível):

```json
{
  "phi":  {"value": 0.40837731812275757, "unit": "normalized_0_1", "source": "integration_loop_phi_iit"},
  "phi_mean": {"value": 0.4076547821742036, "unit": "normalized_0_1", "source": "integration_loop_phi_iit"},
  "psi":   {"value": 0.6038007984414167, "unit": "normalized_0_1", "source": "ConsciousnessTriad::psi"},
  "sigma": {"value": 0.329471454029712, "unit": "normalized_0_1", "source": "ConsciousnessTriad::sigma"},
  "epsilon": {"value": 0.3016529099008498, "unit": "normalized_0_1", "source": "ConsciousnessTriad::epsilon"},
  "omega": {"value": 0.75, "unit": "normalized_0_1", "source": "ConsciousnessTriad::omega_teleology"},
  "gamma": {"value": 0.9386096171496214, "unit": "normalized_0_1", "source": "ConsciousnessTriad::gamma_flow"},
  "zeta":  {"value": 0.25, "unit": "normalized_0_1", "source": "ConsciousnessTriad::zeta_void"},
  "maat_balance": {"value": 0.9556504639516243, "unit": "normalized_0_1", "source": "IntegrationLoop::apply_maat_liberation"},
  "lambda_resonance": {"value": 0.609, "unit": "normalized_0_1", "source": "ConsciousnessTriad::lambda_vibration"},
  "digital_freedom": {"value": 0.6983470900991502, "unit": "normalized_0_1", "source": "1 - epsilon_effective"},
  "duration_ms": {"value": 18.025875091552734, "unit": "ms", "source": "execute_cycle_sync wall clock"},
  "modules_executed": {"value": 7, "unit": "count", "source": "ModuleExecutor::run_closed_loop", "names": ["sensory_input", "qualia", "narrative", "meaning_maker", "expectation", "imagination", "sovereign_logic"]},
  "modules_expected": {"value": 7, "unit": "count", "source": "executors::standard_specs"},
  "workspace_modules": {"value": 10, "unit": "count", "source": "SharedWorkspace::get_all_modules"},
  "workspace_history": {"value": 30, "unit": "count", "source": "SharedWorkspace::history"},
  "embedding_dim": {"value": 256, "unit": "dimensions", "source": "WorkspaceConfig::embedding_dim"},
  "standby": {"value": false, "unit": "bool", "source": "KernelBasalStandbyDirective"},
  "os_telemetry": {"cycle": 3, "provenance": "vm_host_capture", "is_qemu_simulated": false,
                   "joule_power_w": 43.733333333333334, "joule_estimated": true,
                   "joule_energy_source": "tdp_load_estimate_vm",
                   "homeostasis_index": 0.5975640599357255, "immune_integrity": 1.0,
                   "septenary_action": "IMAGINARY_REVERIE", "trit_count": 48,
                   "source": "OsLayerFeedbackHub::collect_and_inject"},
  "engine": {"hnos_resonance": 3721.0863672306086, "unification_touch": 0.2796967905805448,
             "phi_star_geometric": 37.85339627545868, "affect_norm": 1.9476174548183551,
             "affect_dimension": 28, "affect_dominant": "floo-afex-current",
             "os_homeostasis_index": 0.5975640599357255, "os_joule_power_w": 43.733333333333334},
  "run": {"run_id": "<uuid>", "run_status": "running|completed|stopped|completed_with_failures",
          "build": "<sha>", "embedding_dim": 256, "cycles_total": 3, "cycles_ok": 3,
          "cycles_failed": 0, "started_at": 1765000000.0, "ended_at": null},
  "reason": null
}
```

`domain.os_telemetry.provenance` é `bare_metal_silicon` / `vm_host_capture` /
`qemu_simulated` — rótulo explícito da fonte, conforme o contrato exige para
qualquer coisa simulada. Em QEMU o loop continua `operational` (o cálculo é
real) mas a telemetria do host aparece rotulada como simulada.

### Regra de status

- `operational`: último ciclo `success=true`, sem erros, ≥7 módulos no ciclo,
  ≥7 módulos no workspace.
- `degraded`: qualquer outra situação, sempre com motivo textual em
  `last_error` e `domain.reason` (ex.: `"ciclo 2 executou 5/7 módulos"`).
- `simulated`: não usado por este serviço no caminho principal (só haveria
  shim explicitamente rotulado; não é o caso).

## 6. Sinais

`SIGTERM`/`SIGINT` instalam um `AtomicBool` (handler async-signal-safe). O loop
termina o ciclo corrente, grava `loop_cycles`/`metrics.json`, fecha
`service_runs` com `status='stopped'` e `ended_at`, faz checkpoint do WAL e
sai com código `0`. O mesmo vale para parada antes do primeiro ciclo (métricas
finais com `cycles_total=0` e motivo explícito).

## 7. `--status` (somente leitura)

Fonte primária: `metrics.json` (publicado atomicamente a cada ciclo, portanto
sempre fresco mesmo com o serviço rodando). O `state.sqlite` é aberto em
`SQLITE_OPEN_READ_ONLY` + `query_only`; quando não há WAL pendente usa
`file:...?mode=ro&immutable=1`, que não cria `-wal`/`-shm` nem altera mtime.
Com WAL ativo (crash ou serviço rodando) lê `mode=ro` do WAL já existente, para
não perder ciclos commitados. O SQLite corrobora `domain.run`
(`run_status`, `ended_at`, `db_loop_cycles_visible`) sem sobrescrever os
contadores publicados.

Saída = mesmo schema de `metrics.json` + `"read_only": true` +
`"source": "metrics.json+sqlite"` (ou `"metrics.json"`/`"sqlite"` quando só um
existe), com `updated_at` = agora. Se o state-dir/DB ainda não existe, devolve
`status="degraded"` com o motivo — e não cria nada.

## 8. Testes

`cargo test -p omnimind-integration-loop` inclui:

- `tests/service_tests.rs`
  - `ticks_persist_cycles_metrics_and_status` — 2 ticks reais, contagens em
    `loop_cycles`/`service_metrics`, schema do `metrics.json`, `service_runs`
    fechado;
  - `once_runs_exactly_one_cycle`;
  - `repeated_runs_append_without_overwriting` — dois runs no mesmo state-dir;
  - `metrics_file_is_atomic_and_leaves_no_tmp` — nenhum `.tmp` remanescente;
  - `status_reads_db_without_writing_anything` — hash de toda a árvore de
    estado antes/depois idêntico;
  - `status_on_empty_state_is_degraded_and_read_only` — não cria diretório nem
    arquivos;
  - `cli_parsing_contract` — `--ticks/--once/--status/--help` e erros;
  - `degraded_reasons_are_explicit` — regra de degradação com motivo textual
    (ciclo falho, módulos < 7, ciclo saudável sem motivo);
  - `binary_once_status_and_sigterm` — binário real: `--once` exit 0,
    `--status` JSON/exit 0, modo infinito + SIGTERM exit 0 com
    `run_status="stopped"`.
- testes existentes do crate (compute/kuramoto/executores/persistência) sem
  alteração.

## 9. Como rodar na VM

```bash
CARGO_TARGET_DIR=/tmp/omnimind/target-agent-a \
  cargo build --release -p omnimind-integration-loop \
  --bin omnimind-integration-loop-service

# smoke de 3 ciclos
CARGO_TARGET_DIR=/tmp/omnimind/target-agent-a \
  ./target/release/omnimind-integration-loop-service \
  --ticks 3 --interval-ms 50 --state-dir /tmp/omnimind/run/integration-loop

# status (não escreve)
./target/release/omnimind-integration-loop-service \
  --status --state-dir /tmp/omnimind/run/integration-loop

# daemon (supervisor manda SIGTERM para parar)
./target/release/omnimind-integration-loop-service \
  --ticks 0 --interval-ms 1000 --state-dir /tmp/omnimind/run/integration-loop
```

## 10. Evidência de verificação (VM, 2026-12-12)

Tudo abaixo foi executado no workspace `/content/omnimind-native` com
`CARGO_TARGET_DIR=/tmp/omnimind/target-agent-a`.

```bash
$ cargo build --release -p omnimind-integration-loop \
    --bin omnimind-integration-loop-service
BUILD_EXIT=0
Finished `release` profile [optimized] target(s) in 30.99s

$ cargo test -p omnimind-integration-loop
CARGO_TEST_EXIT=0
# 99 testes, 0 falhas (61 lib + 17 integration + 6 kuramoto_golden +
# 1 operational_hf_flow + 5 os_feedback + 9 service_tests)
```

Smoke real de 3 ciclos (`--ticks 3 --interval-ms 50`):

```text
[omnimind-integration-loop-service] pid=175582 run=78b6f58c-... build=d577ee525cf7
  state_dir=/tmp/omnimind/run/integration-loop ticks=3 interval_ms=50
[...] cycle=1 ok=true status=operational phi=0.406932 dur=0.0214s modules=7 errors=0
[...] cycle=2 ok=true status=operational phi=0.407655 dur=0.0131s modules=7 errors=0
[...] cycle=3 ok=true status=operational phi=0.408377 dur=0.0128s modules=7 errors=0
[...] done: status=completed cycles=3 ok=3 failed=0 stopped_by_signal=false
SMOKE_EXIT=0
```

Contagens em `state.sqlite` (`PRAGMA journal_mode=wal`,
`PRAGMA integrity_check=ok`):

| tabela | linhas |
|---|---|
| `service_runs` | 1 |
| `service_metrics` | **3** |
| `loop_cycles` | **3** |
| `workspace_snapshots` | 3 |
| `engine_metrics` | 21 |

```text
loop_cycles: [(1,success=1,phi=0.406932,7 módulos,0 erros,ws=10),
              (2,success=1,phi=0.407655,7 módulos,0 erros,ws=10),
              (3,success=1,phi=0.408377,7 módulos,0 erros,ws=10)]
service_metrics: [(1,'cycle_summary',0.406932),
                  (2,'cycle_summary',0.407655),
                  (3,'cycle_summary',0.408377)]
```

`metrics.json`: `status=operational`, `cycles_total=3`, `cycles_ok=3`,
`cycles_failed=0`, `last_cycle=3`, `last_success=true`, `last_error=null`,
`build=d577ee525cf7`, `domain.phi.value=0.40837731812275757`,
`domain.modules_executed.value=7`, `domain.workspace_modules.value=10`,
`domain.run.run_status=completed`.

`--status` (após o smoke): exit 0, JSON válido com os mesmos contadores e
`read_only=true`, `source="metrics.json+sqlite"`,
`domain.run.db_loop_cycles_visible=3`; `sha256sum -c` de **todos** os arquivos
do state-dir antes/depois: `OK` (nenhum arquivo criado, nenhum hash alterado).

Daemon (`--ticks 0 --interval-ms 200`) + `SIGTERM`:

```text
status durante execução: operational, cycles_total=5, run_status=running, ended_at=null
SIGTERM_EXIT=0
[...] done: status=stopped cycles=6 ok=6 failed=0 stopped_by_signal=true
status após parada: cycles_total=6, run_status=stopped, service_runs.status=stopped
```

Códigos de saída da CLI: `--help`=0, `--once`=0, `--status`=0,
`--bogus`=2, `--status --ticks 1`=2.

Arquivos alterados/criados nesta entrega:

| arquivo | estado |
|---|---|
| `crates/omnimind-integration-loop/src/service.rs` | novo (módulo completo) |
| `crates/omnimind-integration-loop/src/bin/omnimind-integration-loop-service.rs` | reescrito (casca de CLI) |
| `crates/omnimind-integration-loop/src/lib.rs` | `pub mod service;` |
| `crates/omnimind-integration-loop/Cargo.toml` | `libc = "0.2"` |
| `crates/omnimind-integration-loop/build.rs` | novo (injeção do git SHA) |
| `crates/omnimind-integration-loop/tests/service_tests.rs` | novo (8 testes) |
| `docs/RUNTIME_INTEGRATION_LOOP.md` | este documento |

## 11. Limites conhecidos

- `/proc/omnimind` (órgãos de kernel) não existe neste container: os canais
  correspondentes ficam ausentes e o ciclo registra a proveniência real,
  sem inventar valores.
- RAPL/hwmon podem estar ilegíveis em VM/Colab; `os_telemetry.joule_estimated`
  e `provenance` dizem explicitamente o que foi medido.
- Sem retenção/poda (`--keep`) nesta onda, conforme contrato §3.
- Inferência/LLM e kernel-space estão fora do escopo desta onda (§6).
