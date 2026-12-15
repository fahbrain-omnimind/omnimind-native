# Runtime IIT e Shadow — Φ* gaussiano e gêmeo de contrato na VM

Este documento descreve os dois serviços nativos de consciência/telemetria
(`omnimind-iit` e `omnimind-shadow`) em operação contínua na VM:

| Crate | Serviço | `run_id` | Estado |
|---|---|---|---|
| `crates/omnimind-iit` | `omnimind-iit-service` | `iit` | `state.sqlite` + `metrics.json` + Parquet |
| `crates/omnimind-shadow` | `omnimind-shadow-service` | `shadow` | `state.sqlite` + `metrics.json` + Parquet + estado próprio do daemon |

Contrato de referência: [`RUNTIME_CONTRACT.md`](RUNTIME_CONTRACT.md).
Para IIT 4.0 canônica (PyPhi offline sobre séries vivas dos daemons e superclusters)
e sondas Quantum Darwinism no mesmo runtime, ver
[`scripts/iit4_mesh_offline.py`](../../scripts/iit4_mesh_offline.py),
[`scripts/qd_probe_vm.py`](../../scripts/qd_probe_vm.py) e os relatórios publicados
em [`docs/reports_runtime/`](../reports_runtime/).

Caminhos canônicos no supervisor da VM (`$OMNIMIND_RUN_ROOT`, padrão `~/.local/share/omnimind/run`):

```
$OMNIMIND_RUN_ROOT/iit/     state.sqlite  metrics.json  parquet/iit_cycles/...
$OMNIMIND_RUN_ROOT/shadow/  state.sqlite  metrics.json  parquet/shadow_ticks/...
```

---

## 1. `omnimind-iit-service` — Φ* gaussiano com métricas honestas

### 1.1 O que roda por ciclo

1. **Série real da máquina** (`src/telemetry.rs`): deltas de `/proc/stat` por
   core → fração ocupada em `[0,1]`; quando `--dim > n_cores`, entram
   `/proc/meminfo` (RAM usada), `/proc/pressure/cpu` (`some avg10`) e
   `/proc/loadavg` (carga por core). Nenhum RNG, nenhuma fixture.
   - Piso de janela: `/proc/stat` conta jiffies (100 Hz nesta VM). Janelas
     menores que 10 ms devolvem delta 0 e degeneram a série; o amostrador eleva
     o intervalo efetivo para `MIN_INTERVAL_MS = 10` e publica o valor efetivo
     (`sample_interval_ms` no Parquet/DB/`metrics.json`).
   - Canais com variância nula são **descartados e publicados**
     (`dropped_channels`); com menos de 2 canais o ciclo não calcula Φ e vira
     `degraded` com motivo — nunca um Φ inventado.
2. **Φ*** (`src/gaussian_phi.rs`, Oizumi–Amari 2016) — MIP por partições:
   a força bruta enumera **todas** as `2^(D-1)-1` bipartições não ordenadas
   quando `D <= max_exact_dim` (padrão 10) e publica `exact: true`; acima do
   limite usa bisseção espectral (Fiedler) e declara cota superior. O mesmo
   motor é verificado por `tests/gaussian_phi_parity.rs` contra a
   implementação Python de produção (fixture gerado, não digitado).
3. **Métricas honestas** (ver §1.3).
4. **Persistência**: `iit_cycles` + `service_metrics` (SQLite WAL,
   `synchronous=NORMAL`), partição Parquet por ciclo com round-trip verificado
   no mesmo ciclo, `metrics.json` atômico (`.tmp` + `rename`).
5. Parada por SIGTERM/SIGINT → métricas finais, `status=stopped`, exit 0.
   Sinal durante a janela de amostragem **não** publica um Φ de janela
   truncada: o ciclo é descartado e o run encerra.

### 1.2 CLI

```
omnimind-iit-service [--ticks N] [--interval-ms MS] [--state-dir PATH]
    [--dim N] [--samples N] [--sample-interval-ms MS] [--tau N]
    [--method auto|brute-force|spectral] [--max-exact-dim N] [--reg R]
    [--once] [--status]
```

Padrões: `ticks=0`, `interval-ms=1000`, `dim=6`, `samples=192`,
`sample-interval-ms=10`, `tau=1`, `method=auto`, `max-exact-dim=10`,
`reg=1e-8`. `--status` é somente leitura e só aceita `--state-dir`
(qualquer outra flag → exit 2). `--once` e `--ticks` são exclusivos.

Custo por ciclo: `samples × sample_interval_ms` (padrão ≈ 1,9 s); ciclos com
`--interval-ms` menor que a janela ficam limitados pela janela — a cadência
publicada é a real, não a pedida.

### 1.3 Contrato das métricas (o que o número significa)

`domain.phi`:

```json
{
  "value": 0.169974,
  "unit": "nats",
  "metric_id": "iit.phi_star.gaussian.oizumi_amari_2016.brute_force.exact",
  "method": "brute_force",
  "exact": true,
  "search_bound": "exact",
  "partition_coverage": 1.0,
  "normalized_by_k": 0.0370,
  "ceiling": {
    "value": 2.415284,
    "unit": "nats",
    "kind": "mutual_information",
    "source": "I(X_t; X_{t+1}) — informação mútua total do sistema (nats)",
    "fraction": 0.070374,
    "hit": false,
    "violation": false,
    "violation_reason": null
  },
  "ceiling_hit": false,
  "ceiling_violation": false,
  "ceiling_reason": null,
  "statute": "reimplementação numérica de fórmula publicada; não é Φ canônico IIT-3.0/PyPhi nem medida de consciência"
}
```

Regras implementadas:

- **`metric_id` versionado** — inclui método e tipo de busca:
  `.brute_force.exact`, `.brute_force.upper_bound_mip_subset`,
  `.spectral_fiedler.upper_bound_spectral_bisection`.
- **`ceiling` explícito ou `null`** — o teto analítico de Φ* é
  `I(X_t;X_{t+1})` (data processing: Φ* ≤ I). Quando `I` não é finita/positiva,
  `ceiling` é `null` **e** `ceiling_reason` diz por quê. Não existe Φ* numérico
  com teto ausente em silêncio.
- **`exact` só quando o espaço de partições foi coberto.** Com a enumeração
  completa, `brute_force` avalia todas as `2^(D-1)-1` bipartições não
  ordenadas para `D <= max_exact_dim` (padrão 10) e então `exact: true`,
  `search_bound: "exact"` e `partition_coverage: 1.0`; o `metric_id` termina
  em `.brute_force.exact`. Para `D > max_exact_dim` (ou método espectral) o
  conjunto é próprio e Φ* é **cota superior** — `upper_bound_mip_subset` ou
  `upper_bound_spectral_bisection`, com `coverage < 1`. A regra é
  `exact ⇔ brute_force && partitions_evaluated == 2^(D-1)-1`, então o campo
  não é estruturalmente falso. (Antes da correção F4 a enumeração ficava
  presa ao canal `0` com `|m1| <= D/2`: 16/31 = 0,516 em `D=6`, `exact`
  sempre falso e o MIP podia ser uma cota superior.)
- **`ceiling_hit` / `ceiling_violation`** — `hit` quando a fração
  `Φ*/I ∈ [1-ε, 1+ε]`; `violation` quando Φ* excede `I` numericamente
  (artefato de regularização/amostragem) com `violation_reason` explícito.
- **Estacionariedade** — `var1_stationary` / `var1_spectral_radius`: Φ*
  gaussiano pressupõe VAR(1) estacionário; raio ≥ 1 degrada o ciclo com motivo.
- **`domain.series`** publica canais, canais descartados, `n_vars`,
  `n_samples`, `tau`, `cores` e estatística por canal (média/desvio/min/max).
- **`domain.aggregate`** — `cycles_with_phi`, `phi_mean`, `phi_max`,
  `ceiling_hits` (SQL sobre `iit_cycles`).
- **`domain.degraded_reasons`** — lista vazia ⇔ `status=operational`.

Limite declarado: isto é Φ* gaussiano em Rust, **não** Φ canônico IIT-4.0/PyPhi.
A avaliação canônica IIT 4.0 (PyPhi 2.0 sobre superclusters e séries dos daemons)
é executada em paralelo por [`scripts/iit4_mesh_offline.py`](../../scripts/iit4_mesh_offline.py)
(ver [`docs/studies/QUANTUM_IIT_PYPHI_PLAN.md`](../studies/QUANTUM_IIT_PYPHI_PLAN.md)
e [`docs/reports_runtime/iit4_mesh_20261214T235946Z.md`](../reports_runtime/iit4_mesh_20261214T235946Z.md)).

### 1.4 Banco e Parquet

`state.sqlite` (WAL, `synchronous=NORMAL`):

- `service_runs(run_id, started_at, ended_at, status, build)`
- `service_metrics(ts, cycle, key, value, text_value)` — 22 linhas/ciclo
  (17 numéricas + `method`, `metric_id`, `search_bound`, `status`,
  `ceiling_fraction`, `ceiling_hit`)
- `service_state(key, value, updated_at)` — `run_id`, `pid`, `journal_mode`,
  `synchronous`, `metric_id`, `cycles_total`, `last_status`, `last_cycle`,
  `last_phi`, `run_status`
- `iit_cycles(...)` — uma linha por ciclo com Φ*, MI, teto, MIP, `exact`,
  `channels`, `channel_stats`, `parquet_path`, `reason`

Parquet: `parquet/iit_cycles/dt=YYYY-MM-DD/run=<run>/part-<cycle>.parquet`,
schema `omnimind-iit-cycle/v1`, 31 colunas, Snappy, 1 linha por partição.
`reason` e `phi_star`/`ceiling_value` são anuláveis (degradação sem Φ real
persiste `null`, não zero).

### 1.5 Evidência (12/12/2026, VM L4)

```
$ cargo build --release -p omnimind-iit                     # exit 0
$ cargo test -p omnimind-iit                                # 25 testes, 0 falhas
   18 lib: 6 motor (lib.rs), 2 de enumeração/partições (gaussian_phi.rs —
          cobertura 2^(d-1)-1 para D=1..10 e D=6 com as 720 permutações de
          canal), 7 do serviço (service.rs), 3 de snapshot
    1 gaussian_phi_parity (fixture Python, tol 1e-9; D=4/6 com 7/31 partições)
    4 service_bin (3 ciclos, --status, SIGTERM, --once)
    2 service_parity (paridade pelo caminho do serviço + semântica de teto)

$ omnimind-iit-service --ticks 3 --interval-ms 100 --samples 192 --dim 6 \
      --state-dir /tmp/omnimind/run/iit                     # exit 0
# (build ANTES da correção F4 — histórico: enumeração truncada, 16/31)
cycle=1 status=operational dim=6 samples=192 phi*=0.100274 ceiling=1.740473 partitions=16 radius=0.9660 parquet_ok=true
cycle=2 status=operational dim=6 samples=192 phi*=0.031283 ceiling=2.132069 partitions=16 radius=0.9350 parquet_ok=true
cycle=3 status=operational dim=6 samples=192 phi*=0.169974 ceiling=2.415284 partitions=16 radius=0.9470 parquet_ok=true
run encerrado status=operational ciclos=3 ok=3 falhas=0 parquet_partitions=3 parquet_rows=3

$ omnimind-iit-service --ticks 1 --interval-ms 100 --samples 192 --dim 6 \
      --state-dir /tmp/omnimind/work/iit_smoke               # build PÓS-F4
cycle=1 status=operational dim=6 samples=192 phi*=0.013318 ceiling=0.826292 hit=false partitions=31 radius=0.8088 parquet_ok=true dur_ms=2017.7
run encerrado status=operational ciclos=1 ok=1 falhas=0 parquet_partitions=1 parquet_rows=1
# metrics.json (pós-F4):
#   metric_id = iit.phi_star.gaussian.oizumi_amari_2016.brute_force.exact
#   exact = true | search_bound = "exact" | partition_coverage = 1.0
#   domain.mip.partitions_evaluated = 31

$ omnimind-iit-service --status --state-dir /tmp/omnimind/run/iit   # exit 0
status=operational read_only=true writes=0
db.journal_mode=wal db.synchronous=1
db.tables={service_runs:1, service_metrics:66, service_state:9, iit_cycles:3}
db.phi_aggregate={cycles_with_phi:3, phi_mean:0.1004, phi_max:0.1700, ceiling_hits:0}
# sha256 do state.sqlite idêntico antes/depois do --status

$ (SIGTERM no modo --ticks 0)                                # exit code 0
run encerrado status=stopped ciclos=2 ok=2 falhas=0 sinal=true
# último ciclo persistido: n_samples=192 (janela truncada descartada)
```

Leitura externa do lake (pyarrow 23.0.1):

```
iit: 3 partições, 1 linha, 31 colunas
part-000003: {cycle: 3, status: operational, phi_star: 0.0524, ceiling_value: 2.2799, method: brute_force}
```

---

## 2. `omnimind-shadow-service` — contrato do gêmeo, sem duplicar o daemon

### 2.1 Relação com o daemon (importante)

O serviço **não reimplementa** `SovereignGemelo54Daemon`. Cada tick chama
`tick_once()` do crate `omnimind-shadow` (o mesmo motor de
`omnimind-gemelo-daemon`: veredito ternário Kleene + Hamming `[7,4,3]`,
contrato de persistência, frame OSH/OMNIHOT1, modos observer / full-twin /
auto-failover) e o envolve no contrato de runtime.

Dois bancos, papéis distintos:

| Banco | Dono | Conteúdo |
|---|---|---|
| `<state_dir>/state.sqlite` | serviço | `service_runs`, `service_metrics`, `service_state`, `shadow_ticks` |
| `<state_dir>/gemelo_daemon.sqlite` | daemon | `gemelo_snapshots`, `shadow_telemetry`, `kernel_ternary_sync`, `_migrations` |

Artefatos do daemon ficam no `state_dir` (isolados por instância):
`gemelo_state.json`, `gemelo_contract_monitor.json`,
`ancestral_nutrients/nutrient_<hash8>.json`; o frame NSH continua na
superfície compartilhada (`/dev/shm/omnimind_gemelo_observer.bin`) ou em
`--shm-path`.

### 2.2 CLI

```
omnimind-shadow-service [--ticks N] [--interval-ms MS] [--state-dir PATH]
    [--mode observer|full-twin|auto-failover] [--project-root PATH]
    [--shm-path PATH] [--stale-threshold-s S] [--kernel-ternary]
    [--once] [--status]
```

`--project-root` (ou `PROJECT_ROOT`) define onde o gêmeo procura
`data/current_sovereign_state.json` e `data/consciousness/dodecatiad_live.json`.
`--kernel-ternary` é opt-in e só habilita o bridge `/proc/omnimind` quando o
shim existe; sem ele o modo é declarado `off`. SIGTERM/SIGINT executam o rito
de deglutição (`shutdown_and_deglutition`) e saem com 0.

### 2.3 Status e motivos (honestidade)

- `observer_only`/`auto_failover` sem failover: `degraded` com motivo
  explícito quando o **primário está ausente** (`main_state_exists=false`);
  a mensagem nomeia o caminho ausente.
- Também degradam: contrato sem relatório, `fresh_enough=false`,
  `decoupled_but_linked=false`, frame NSH não publicado
  (`nsh_published=false`), `/proc/meminfo` vazio.
- `full-twin`: não exige primário externo nem frame NSH de observer;
  exige `loop_result` do `omnimind-integration-loop` ativo. **Na VM atual
  (`scripts/omnimind_vm_supervisor.sh`), o `shadow` opera em `--mode full-twin`
  com `status=operational` (`kind=native_full_twin`)**, mantendo `verdict`
  advisory-only (`authority: "advisory_only — nunca executa kill/restart"`).

`domain` publica: `twin` (modo, kind, failover, caminho e tamanho do banco do
daemon), `verdict` (Kleene, síndrome, canal faltoso, hold, tryte), `gates`
(os 6 trits do tryte empacotado decodificados em
`pressure/thermal/il_fresh/shm_ok/kleene/syndrome` + `negative_gates` +
codeword de integridade), `contract` (as 5 flags + frescor por arquivo),
`nsh` (caminho, publicado, bytes reais do frame), `machine`
(pressão, RAM, load, temperatura, idade do primário), `aggregate`
(histograma Kleene e holds), `parquet`, `degraded_reasons`, `run`.

### 2.4 Banco e Parquet

`shadow_ticks(run_id, cycle, ts, status, mode, kind, failover_engaged, kleene,
syndrome_7, faulty_channel, advisory_hold, tryte, nsh_published,
nsh_frame_bytes, contract_*, primary_age_s, sigma, maat, phi, psi, epsilon,
pressure_level, mem_used_pct, load1, max_cpu_temp_c, duration_ms,
parquet_path, reason)`; `service_metrics` grava 19 linhas/tick.
Parquet: `parquet/shadow_ticks/dt=.../run=<run>/part-<cycle>.parquet`,
schema `omnimind-shadow-tick/v1`, 32 colunas, Snappy.

### 2.5 Evidência (12/12/2026, VM L4)

```
$ cargo build --release -p omnimind-shadow                  # exit 0
$ cargo test -p omnimind-shadow                             # 43 testes, 0 falhas
   36 lib (5 do serviço + 3 de snapshot + 28 preexistentes)
    4 service_bin (3 ticks, --status, SIGTERM+deglutição, --once)
    2 gemelo_daemon (end-to-end observer / auto-failover)
    1 mps-export (preexistente)

$ omnimind-shadow-service --ticks 3 --interval-ms 100 --mode observer \
      --project-root /content/omnimind-native \
      --state-dir /tmp/omnimind/run/shadow                  # exit 0
tick=1 status=degraded kleene=- syndrome=1 hold=true nsh=true tryte=-62 pressure=nominal parquet_ok=true
tick=2 status=degraded kleene=- syndrome=1 hold=true nsh=true tryte=-62 pressure=nominal parquet_ok=true
tick=3 status=degraded kleene=- syndrome=1 hold=true nsh=true tryte=-62 pressure=nominal parquet_ok=true
deglutição concluída — nutriente nutrient_3ff26b23.json preservado
motivo: primário ausente (.../data/current_sovereign_state.json)

$ omnimind-shadow-service --status --state-dir /tmp/omnimind/run/shadow  # exit 0
status=degraded read_only=true writes=0
db.journal_mode=wal db.synchronous=1
db.tables={service_runs:1, service_metrics:57, service_state:10, shadow_ticks:3}
db.aggregate={ticks:3, advisory_holds:3, nsh_published:3, kleene:{neg:3,trmu:0,pos:0}}
daemon_store={gemelo_daemon.sqlite: 69 kB, gemelo_state.json: 8,7 kB, contract_monitor: 3,0 kB}
gates={pressure:1, thermal:0, il_fresh:-1, shm_ok:1, kleene:-1, syndrome_gate:0}
gates.negative_gates=["il_fresh"]   # pulso basal do kernel ausente ⇒ NEG ⇒ hold
nsh={published:true, frame_bytes:719}
# sha256 do state.sqlite idêntico antes/depois do --status

$ (SIGTERM no modo --ticks 0, --interval-ms 50)             # exit code 0
run encerrado status=stopped ticks=61 sinal=true
deglutição concluída — nutriente preservado
```

Leitura externa do lake (pyarrow 23.0.1):

```
shadow: 3 partições, 1 linha, 32 colunas
part-000003: {cycle:3, status:degraded, kind:observer, kleene:-1, syndrome_7:1,
              advisory_hold:1, tryte:-62, nsh_published:1, pressure_level:nominal}
```

Banco do daemon conferido à parte (não é o banco do serviço):

```
gemelo_daemon.sqlite: gemelo_snapshots=3, shadow_telemetry=3, journal=wal
```

---

## 3. Como reproduzir

```bash
cd /content/omnimind-native
export OMNIMIND_RUN_ROOT="${OMNIMIND_RUN_ROOT:-$HOME/.local/share/omnimind/run}"

cargo build --release -p omnimind-iit -p omnimind-shadow
cargo test  -p omnimind-iit -p omnimind-shadow

BIN=target/release
$BIN/omnimind-iit-service --ticks 3 --interval-ms 100 --samples 192 --dim 6 \
    --state-dir "$OMNIMIND_RUN_ROOT/iit"
$BIN/omnimind-iit-service --status --state-dir "$OMNIMIND_RUN_ROOT/iit"

$BIN/omnimind-shadow-service --ticks 3 --interval-ms 100 --mode full-twin \
    --project-root /content/omnimind-native --state-dir "$OMNIMIND_RUN_ROOT/shadow"
$BIN/omnimind-shadow-service --status --state-dir "$OMNIMIND_RUN_ROOT/shadow"
```

## 4. Estado atual observado na VM (2026-12-15) & Limites declarados

- **Estado vivo observado (`$OMNIMIND_RUN_ROOT`)**:
  - `iit`: `status=operational`, `cycles_total=2884`, `cycles_with_phi=16339` (acumulado no SQLite), `phi_mean≈0.0544`, `phi_max≈0.3703`, `exact=true`, `search_bound="exact"`, `partition_coverage=1.0`.
  - `shadow`: `status=operational`, `mode="native_full_twin"`, `cycles_total=7764`, `ticks=46064` (acumulado no SQLite), `authority="advisory_only — nunca executa kill/restart"`.
- Φ* gaussiano ≠ Φ canônico IIT-4.0/PyPhi; para IIT 4.0 canônica na mesma VM, usar `scripts/iit4_mesh_offline.py`.
- A busca exaustiva cobre as `2^(D-1)-1` bipartições não ordenadas para
  `D <= max_exact_dim` (padrão 10) e publica `exact: true` /
  `search_bound: "exact"`; acima disso (ou com método espectral) o valor é
  cota superior, declarada por `search_bound`/`partition_coverage`.
- A janela de amostragem padrão é curta (192 × 10 ms): a covariância é
  estimada com ruído amostral; o mesmo motor é o que passa na paridade Python.
- Nesta VM (`/proc` de container) o pico de `pressure` pode ficar em
  `moderate` sob carga dos outros serviços; o valor é o real medido, não
  calibrado por baseline de outra máquina.
- O gêmeo em modo `observer` sem primário externo reporta `degraded` por contrato;
  em produção na VM pelo supervisor (`scripts/omnimind_vm_supervisor.sh`), o `shadow`
  roda em `--mode full-twin` como `operational`.
