# Serviço de engines do `omnimind-kernel-core`

`omnimind-kernel-engines-service` é o serviço de runtime do crate
`omnimind-kernel-core` (agente C, onda 1). Ele executa por ciclo os engines
**reais** do crate — não há mock, fixture ou valor sintético no caminho
principal — e persiste tudo em SQLite (WAL) + `metrics.json` atômico, conforme
`docs/design/RUNTIME_CONTRACT.md`.

- Binário principal: `crates/omnimind-kernel-core/src/bin/omnimind-kernel-engines-service.rs`
- Alias de manifesto: `crates/omnimind-kernel-core/src/bin/omnimind-kernel-core-service.rs`
  (mesma implementação; é o nome registrado em `runtime/manifest.yaml` como
  `service`/`binary`, então o supervisor do agente D o encontra sem mudanças)
- Implementação: `crates/omnimind-kernel-core/src/engines_service.rs`
- `run_id` / diretório padrão: `kernel-core` → `$OMNIMIND_RUN_ROOT/kernel-core`
- DB: `$OMNIMIND_RUN_ROOT/kernel-core/state.sqlite` (WAL, `synchronous=NORMAL`)
- Métricas: `$OMNIMIND_RUN_ROOT/kernel-core/metrics.json`

## 1. CLI

```
omnimind-kernel-engines-service [OPÇÕES]
  --ticks N          número de ciclos (0 = infinito; padrão 0)
  --interval-ms MS   espera entre ciclos (padrão 1000)
  --state-dir PATH   diretório de estado (padrão $OMNIMIND_RUN_ROOT/kernel-core,
                     ou $OMNIMIND_STATE_ROOT/<run_id>)
  --once             um ciclo e sai
  --status           imprime JSON de status e sai (SOMENTE LEITURA)
  -h/--help, -V/--version
```

Exit codes: `0` sucesso/SIGTERM/SIGINT, `1` erro fatal (ex.: DB inacessível),
`2` uso inválido.

`--status` nunca escreve: abre o SQLite em modo somente leitura e, quando não
existe `-shm` (nenhum writer ativo), usa `file:...?immutable=1` para não criar
`-wal`/`-shm`. Isso é testado por comparação de `sha256`, tamanho, `mtime` e
listagem de diretório antes/depois (`test_status_snapshot_is_read_only`).

`--ticks 0` + SIGTERM/SIGINT: o handler `libc::signal` só levanta um
`AtomicBool`; o loop dorme em fatias de 25 ms (`sleep_interruptible`), grava
métricas finais, marca `service_runs.status='stopped'` e sai com `0`.

## 2. Pipeline do ciclo

Ordem real de execução em `EnginesService::run_cycle` — cada engine consome a
saída real do anterior no mesmo ciclo:

| # | Engine | Chamada | Fonte dos dados |
|---|---|---|---|
| 1 | Kernel | `TranscendentKernel::compute_physics(None)` | sensores `/proc` + `/sys` via `MemoryThermodynamicLedger` / `SomaticSensor`; estado interno do próprio kernel |
| 2 | Dodecatiad 12+1 | `DodecatiadDefender::update_from_system_state` (dentro do kernel) + `telemetry_snapshot` + `get_full_sovereign_status` | `SystemState` do ciclo 1 |
| 3 | Freud 10D | `build_perception(SystemState)` → `Freud10DApparatus::forward` | escalares Φ, Ψ, σ, ε, Ω reais do `SystemState` do ciclo |
| 4 | Desire (ε) | `DesireEngine::calculate_epsilon_desire(phi, 10, 100)` | Φ do ciclo |
| 5 | Quantum bridge | leitura de `kernel.last_quantum_decision` | `PulsatileQuantumAllocator::evaluate_with_headroom` executado no ciclo |
| 6 | Multi-lattice | leitura de `kernel.last_multi_lattice` | `MultiLatticeOrchestrator::collect_once_with_cycle` executado no ciclo |
| 7 | Bio-Neuro (`bio_neuro`) | telemetria neural/bio-acoplada do ciclo | Estado somático e métricas do ciclo (totalizando **7 engines / 93 métricas** no `kernel-core` atual) |

O kernel recebe um `DodecatiadDefender` **privado** (`Arc<RwLock<…>>` via
`TranscendentKernel::with_defender`) e um diretório de artefatos explícito
(`new_with_runtime_dir`), então nenhum artefato escapa do `--state-dir` e o
singleton global do crate não é mutado (evita corrida entre serviços/testes).

Percepção do Freud 10D: `epsilon_effective` não existe como canal separado no
`SystemState`, então é o próprio ε — declarado na origem
(`build_perception(SystemState{phi,psi,sigma,epsilon,omega})`), não inventado.
O modo de percepção (`v1_base_scalars_only`) e a origem
(`kernel_core::SystemState(cycle=N, debug_terms=0)`) vão para o DB e para o
`metrics.json`.

### Engines deliberadamente NÃO executados

- `deep_research_synthesis_scan` / `SDSSExplorer::sdss_consciousness_search`:
  geram dados astronômicos aleatórios (`rand`). Executá-los e publicá-los como
  métrica real violaria "nunca inventar valores"; ficam fora do pipeline.
- `paradox_orchestrator_process`: `rand` puro; mesma razão.
- `omnimind-freud10d-loader` (binário auxiliar): depende de
  `/proc/omnimind/freud10d_state` (kernel-space, não existe no container);
  continua sendo o loader documentado como guest/i5, não é o serviço.

## 3. Banco (`state.sqlite`)

WAL + `synchronous=NORMAL` (logado na abertura:
`[kernel-engines] sqlite journal_mode=wal synchronous=1 (1=NORMAL)`).
Migrações idempotentes (`CREATE TABLE IF NOT EXISTS`).

```sql
service_runs(run_id TEXT PRIMARY KEY, started_at REAL, ended_at REAL,
             status TEXT, build TEXT)              -- running/completed/stopped
service_metrics(id, ts REAL, cycle INTEGER, key TEXT, value REAL,
                text_value TEXT, unit TEXT, origin TEXT, reason TEXT, run_id)
engine_metrics(id, ts REAL, cycle INTEGER, engine TEXT, metric TEXT,
               value REAL, text_value TEXT, unit TEXT, origin TEXT,
               status TEXT, reason TEXT, run_id)
engine_cycles(cycle INTEGER PRIMARY KEY, ts REAL, duration_ms REAL,
              status TEXT, engines_ok INTEGER, engines_degraded INTEGER,
              detail_json TEXT, run_id)
```

- `service_metrics`: as 5 chaves canônicas do contrato por ciclo —
  `phi` (nats), `psi`, `sigma`, `maat`, `epsilon` (dimensionless), cada uma com
  `unit` e `origin`.
- `engine_metrics`: todas as métricas por engine (≈87 linhas/ciclo), com
  `status` do engine na linha e `reason` quando indisponível.
- `engine_cycles`: 1 linha por ciclo (é a contagem canônica de ciclos).
- Retenção: tudo é mantido (poda `--keep` fica para o futuro, como no contrato).

Regra de nulos: métrica indisponível grava `value=NULL` **e**
`reason != NULL` (ex.: `freud10d.pleasure` no ciclo 1 →
`no_prior_tension_in_history`). Valores não finitos nunca são gravados
(`MetricSample::number` converte para `NULL` + `non_finite_value`).

## 4. `metrics.json` (schema do contrato)

```json
{
  "service": "omnimind-kernel-engines-service",
  "status": "operational",
  "pid": 169924,
  "started_at": 1797082342.307,
  "updated_at": 1797082342.572,
  "build": "d577ee525cf7",
  "state_dir": "$OMNIMIND_RUN_ROOT/kernel-core-servico-c",
  "db_path": "$OMNIMIND_RUN_ROOT/kernel-core-servico-c/state.sqlite",
  "cycles_total": 3,
  "cycles_ok": 3,
  "cycles_failed": 0,
  "last_cycle": 3,
  "last_success": true,
  "last_error": null,
  "domain": {
    "engines": {
      "kernel":       {"status": "operational", "reason": null, "metrics": { "...": {} }},
      "dodecatiad":   {"status": "operational", "reason": null, "metrics": { "...": {} }},
      "freud10d":     {"status": "operational", "reason": null, "metrics": { "...": {} }},
      "desire":       {"status": "operational", "reason": null, "metrics": { "...": {} }},
      "quantum_bridge": {"status": "operational", "reason": null, "metrics": { "...": {} }},
      "multilattice": {"status": "operational", "reason": null, "metrics": { "...": {} }}
    },
    "core": {
      "phi":    {"value": 15.0,     "unit": "nats",          "origin": "TranscendentKernel::compute_physics -> SystemState"},
      "psi":    {"value": 13.0,     "unit": "dimensionless", "origin": "TranscendentKernel::compute_physics -> SystemState"},
      "sigma":  {"value": 0.11,     "unit": "dimensionless", "origin": "TranscendentKernel::compute_physics -> SystemState"},
      "maat":   {"value": 0.574852, "unit": "dimensionless", "origin": "TranscendentKernel::compute_physics -> SystemState"},
      "epsilon":{"value": 0.949816, "unit": "dimensionless", "origin": "TranscendentKernel::compute_physics -> SystemState"}
    },
    "cycle_duration_ms": {"value": 38.46, "unit": "ms", "origin": "EnginesService::run_cycle"}
  }
}
```

Cada métrica é `{value|text, unit, origin, reason?}`. Escrita atômica:
`metrics.json.tmp.<pid>` + `fsync` + `rename`, a cada ciclo, no start e no
shutdown.

## 5. Catálogo de métricas por engine

| Engine | Métricas | Unidade | Origem |
|---|---|---|---|
| kernel | `phi`, `phi_sovereign`, `psi`, `sigma`, `omega`, `maat`, `epsilon`, `free_energy`, `entropy`, `complexity`, `phase_lock`, `closeness_index`, `availability_p_mu_nu`, `shear_tension`, `thermodynamic_cost`, `betti_0/1`, `intent_valid`, `volition` | nats / index / dimensionless / count / joules / bool / enum | `TranscendentKernel::compute_physics` + motores internos (`HybridTopologicalEngine`, `SovereignDuality`, `SomaticSensor`, bion, freire, sutura R-S-I) |
| dodecatiad | `csi`, `gns`, `sinthoma`, `qec_coherence`, `houses_count`, `house_<13 casas>`, `atlas_count`, `kilombo_count`, `total_centers`, `cci`, `memory_integrity`, `decay_rate`, `alert_level`, `sovereignty`, `quads_count` | index / score / potential / count / gns_per_hour / enum | `update_from_system_state`, `telemetry_snapshot`, `get_full_sovereign_status`, `HavengaCognitiveDecayModel`, `CoupledCognitionModel` |
| freud10d | 10 dimensões (`phi`, `psi`, `omega`, `theta`, `upsilon`, `xi`, `zeta`, `eta`, `kappa`, `lambda_`), `consciousness_omega`, `tension`, `pleasure`, `n_neurons`, `perception_mode`, `perception_source` | dimensionless / count / enum / provenance | `Freud10DApparatus::forward` (5 iterações `tanh(Wᵀ·s)`), `tension_history` = Σ\|state\|, `pleasure_history` = −Δtensão |
| desire | `epsilon_desire`, `lack_of_being`, `phi_input`, `max_phi_theoretical` | dimensionless / nats | `DesireEngine::calculate_epsilon_desire` (paridade Python: 10/100), `PHI_STARK_TARGET` |
| quantum_bridge | `allocated_qubits`, `previous_allocated_qubits`, `allocation_pressure`, `rsi_level`, `thermo_level`, `allocation_mode`, `reason` | count / dimensionless / level / enum | `PulsatileQuantumAllocator::evaluate_with_headroom` |
| multilattice | `l_multilattice_var`, `thermal_hysteresis_h_t`, `cpu_headroom`, `record_duration`, `sector5_level`, `telemetry_environment`, `provenance_label`, `is_qemu_simulated`, `volition_policy` | variance / ratio / ms / enum / provenance | `MultiLatticeOrchestrator::collect_once_with_cycle`, `detect_telemetry_environment` |

## 6. Status: `operational` / `degraded` / `simulated`

`aggregate_status` aplica, sobre os 6 engines:

- algum `failed` ou `degraded` → `degraded` (o motivo fica em
  `domain.engines.<engine>.reason` e em `engine_metrics.reason`);
- todos `simulated` → `simulated`;
- caso contrário → `operational`.

Degradações reais previstas: `intent_valid=false` (Axioma da Dualidade bloqueou
o ciclo), `houses_count != 13`, `csi/gns` não finitos, ausência de decisão
quântica ou de registro multi-lattice no ciclo, estado do kernel indisponível
(pânico capturado por `catch_unwind`; o ciclo vira `cycles_failed` e o motivo em
`last_error`).

`simulated` só aparece quando o próprio multi-lattice declara
`telemetry_environment=qemu_simulated`; em VM/container ele reporta
`vm_host_capture`, que é procedência real de captura de `/proc`, não emulação.

## 7. Testes

Novos testes em `engines_service` (8), somando aos 201 existentes:

| Teste | Garante |
|---|---|
| `test_parse_cli_full_and_defaults` | `--ticks/--interval-ms/--state-dir/--once/--status`, erros de parse |
| `test_metric_sample_null_and_reason` | NaN → `null` + `non_finite_value`; indisponível → `null` + motivo |
| `test_aggregate_status_rules` | regras operational/degraded/simulated |
| `test_service_two_cycles_persist_db_and_metrics` | 2 ciclos: DB (3 tabelas + runs), 261+ linhas, `metrics.json` (cycles/ok/failed/domain), WAL, `pleasure` NULL→real, sem NaN |
| `test_status_snapshot_is_read_only` | `--status` não cria arquivos, não muda `sha256`/`mtime`/contagens |
| `test_status_snapshot_absent_state_is_empty_and_readonly` | diretório vazio → `status=absent` e nenhum arquivo criado |
| `test_run_honours_stop_flag` | loop infinito para por flag (proxy do SIGTERM), `service_runs='stopped'` |
| `test_sleep_interruptible_wakes_early` | espera acorda em ≤600 ms quando sinalizada |

## 8. Evidência de aceitação (executada em 2026-12-12, container da VM)

Build e testes (target isolado `CARGO_TARGET_DIR=target`):

```
$ cargo build --release -p omnimind-kernel-core --bins
Finished `release` profile [optimized] target(s) in 3m 19s      # exit 0

$ cargo test -p omnimind-kernel-core
running 209 tests
test result: ok. 209 passed; 0 failed; 0 ignored           # 201 antigos + 8 novos
```

Smoke 3 ticks (exit 0), estado isolado para não colidir com o serviço do
supervisor:

```
$ omnimind-kernel-engines-service --ticks 3 --interval-ms 50 \
      --state-dir $OMNIMIND_RUN_ROOT/kernel-core-servico-c
[kernel-engines] sqlite journal_mode=wal synchronous=1 (1=NORMAL)
[kernel-engines] cycle=1 ok=true status=operational duration_ms=69.06 engines=kernel:operational,dodecatiad:operational,freud10d:operational,desire:operational,quantum_bridge:operational,multilattice:operational
[kernel-engines] cycle=2 ... duration_ms=38.01 ...
[kernel-engines] cycle=3 ... duration_ms=38.46 ...
[kernel-engines] exit status=operational cycles_total=3 ok=3 failed=0 signal=false
EXIT=0
```

Linhas no DB (leitura `immutable=1`, sem criar `-wal`):

```
service_runs:    1
service_metrics: 15   (5 chaves × 3 ciclos)
engine_metrics:  261  (87 por ciclo: kernel 23, dodecatiad 28, freud10d 16,
                       desire 4, quantum_bridge 7, multilattice 9)
engine_cycles:   3    (1,2,3 — operational, 6 engines_ok, 0 degraded)
indisponíveis (value IS NULL AND text_value IS NULL): 1
   -> (cycle=1, freud10d, pleasure, no_prior_tension_in_history)
não-finitos gravados: 0
```

Amostras reais de `engine_metrics` (ciclo 3):

```
('phi', 15.0, 'nats')                  ('psi', 13.0, 'dimensionless')
('sigma', 0.11)                        ('maat', 0.574852)
('epsilon', 0.949816)                  ('dodecatiad.csi', 0.43299)
('dodecatiad.gns', 3.515)              ('dodecatiad.cci', 0.341215)
('dodecatiad.house_phi', 15.0)         ('freud10d.omega', 0.582318)
('freud10d.tension', 4.302905)         ('freud10d.pleasure', 1.43e-06)
('desire.epsilon_desire', 0.949816)    ('quantum_bridge.allocated_qubits', 8)
('multilattice.sector5_level', 'green') ('multilattice.telemetry_environment', 'vm_host_capture')
```

`--status` (somente leitura), duas execuções, exit 0 e saída idêntica:

```
$ omnimind-kernel-engines-service --status --state-dir <dir>
EXIT_1=0 / EXIT_2=0 ; diff => IDENTICOS
antes  : state.sqlite sha256=c0745ad1… 90112 bytes mtime=1797082342
depois : state.sqlite sha256=c0745ad1… 90112 bytes mtime=1797082342
metrics.json idem; nenhum arquivo novo no diretório
cycles_total=3, db_cycles=3, rows={engine_cycles:3, engine_metrics:261,
service_metrics:15, service_runs:1}, last_engine_cycle.cycle=3
```

SIGTERM em modo infinito, reproduzível com `timeout --preserve-status`:

```
$ timeout --preserve-status --signal=TERM 3 omnimind-kernel-engines-service \
      --ticks 0 --interval-ms 100 --state-dir <dir>
[kernel-engines] exit status=operational cycles_total=21 ok=21 failed=0 signal=true
EXIT_APOS_SIGTERM=0
service_runs: ('stopped', ended_at NOT NULL) ; engine_cycles: 21
metrics: status=operational, cycles_total=21, last_success=true
```

Alias de manifesto (`omnimind-kernel-core-service`, o nome que o supervisor do
agente D usa) — mesma implementação:

```
$ omnimind-kernel-core-service --once --state-dir <dir>   # EXIT=0, 1 ciclo, 5 service_metrics
$ omnimind-kernel-core-service --version                  # EXIT=0
$ omnimind-kernel-core-service --help                     # EXIT=0
$ omnimind-kernel-core-service --bogus                    # EXIT=2
```

## 9. Integração real com o supervisor (agente D)

O supervisor de `runtime/` já subiu este serviço pelo alias de manifesto, sem
nenhuma alteração de contrato. Evidência em `$OMNIMIND_RUN_ROOT/kernel-core/`:

```
$ tail -3 $OMNIMIND_RUN_ROOT/kernel-core/service.log
[kernel-engines] cycle=4 ok=true status=operational duration_ms=41.32 engines=kernel:operational,...
[kernel-engines] cycle=5 ok=true status=operational duration_ms=44.49 engines=kernel:operational,...
[kernel-engines] exit status=operational cycles_total=5 ok=5 failed=0 signal=true
```

`state.sqlite` com 5 ciclos e `metrics.json` com `cycles_total=5` consistentes
após o SIGTERM do supervisor. Ou seja: o nome do binário no manifesto
(`omnimind-kernel-core-service`) e o `db_path`/`metrics_path` do manifesto
batem com o que o serviço grava.

## 10. Notas de integração

- `runtime/manifest.yaml` (agente D) registra `service/binary =
  omnimind-kernel-core-service`, `run_id = kernel-core`,
  `db_path = $OMNIMIND_RUN_ROOT/kernel-core/state.sqlite`. Por isso existem os
  dois binários: o nome pedido para este módulo
  (`omnimind-kernel-engines-service`) e o alias do manifesto. Ambos têm o
  mesmo `--state-dir` padrão e o mesmo schema, então supervisor/agregador
  funcionam sem edição. Se o manifesto for atualizado, basta manter um deles.
- `service` no `metrics.json` é sempre `omnimind-kernel-engines-service`
  (nome canônico do módulo), independente do binário usado.
- `build` = `$OMNIMIND_BUILD_SHA` → `git rev-parse --short=12 HEAD` →
  `pkg:<versão>`. Rodando fora do repo (ex.: CWD `/tmp`) cai no fallback
  `pkg:0.1.0`.
- Artefatos auxiliares do kernel (`multilattice/*.json`, `dodecatiad/…`) ficam
  dentro do `--state-dir`; o ledger térmico do kernel usa `/tmp/thermo`
  internamente (comportamento pré-existente do crate, sem escrita de estado).
- Não editar: `runtime/`, `docs/` de outros agentes, `Cargo.toml` raiz.
  Alterações deste módulo: `Cargo.toml` do crate (dep `libc`), `lib.rs`,
  `kernel.rs` (construtor `new_with_runtime_dir` + `with_defender`),
  `engines_service.rs`, os dois bins e este doc.
