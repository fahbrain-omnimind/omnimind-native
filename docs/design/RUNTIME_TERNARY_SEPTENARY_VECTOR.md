# Serviços `omnimind-ternary`, `omnimind-septenary` e `omnimind-vector`

Onda 2 do runtime: os três crates deixam de ser só biblioteca e passam a rodar
como **serviços completos** — processo próprio, `state.sqlite` (WAL,
`synchronous=NORMAL`), `metrics.json` atômico, partições Parquet por ciclo e
encerramento gracioso em SIGTERM/SIGINT — conforme
[`docs/RUNTIME_CONTRACT.md`](RUNTIME_CONTRACT.md).

Regras de ouro respeitadas:

- **Sem Qdrant.** O `omnimind-vector-service` usa apenas Parquet + SQLite; o
  caminho `dual_store`/Qdrant continua existindo como biblioteca legada, mas
  não é acionado pelo serviço (nem por dependência de rede).
- **Cada máquina tem seu banco.** Toda calibração é uma EMA dos canais desta
  máquina, persistida no próprio `state.sqlite`; não há baseline do i5, nem
  importação de `data/` de outro host.
- **Sem stub no caminho principal.** Cada ciclo chama as funções reais do
  crate (trits/trytes/Kleene/Hamming/membrana; 7 passos do navegador
  septenário; store vetorial + buscas cosine/ternária). Ausência de fonte vira
  `null` + `reason` ou `status=degraded`, nunca valor inventado.

## 1. Inventário

| Crate | Serviço (`metrics.json.service`) | Binário | `run_id` | `state-dir` padrão |
|---|---|---|---|---|
| `omnimind-ternary` | `omnimind-ternary-service` | `crates/omnimind-ternary/src/bin/omnimind-ternary-service.rs` | `ternary` | `/tmp/omnimind/run/ternary` |
| `omnimind-septenary` | `omnimind-septenary-service` | `crates/omnimind-septenary/src/bin/omnimind-septenary-service.rs` | `septenary` | `/tmp/omnimind/run/septenary` |
| `omnimind-vector` | `omnimind-vector-service` | `crates/omnimind-vector/src/bin/omnimind-vector-service.rs` | `vector` | `/tmp/omnimind/run/vector` |

Cada crate carrega os módulos `telemetry` (leitura da máquina) e `service`
(CLI/DB/ciclo/métricas). `omnimind-ternary` e `omnimind-septenary` têm também
`snapshot` (lake Parquet de ciclos); no `omnimind-vector` o Parquet **é** o
domínio (o corpus), escrito pela própria API `ParquetVectorStore`.

Arquivos de estado por serviço:

```
/tmp/omnimind/run/<run_id>/
├── state.sqlite            # WAL, synchronous=NORMAL
├── metrics.json            # escrita atômica (.tmp + fsync + rename)
└── parquet/                # partições por ciclo (ternary/septenary)
    └── <tabela>/dt=YYYY-MM-DD/run=<run_id>/part-<cycle>.parquet
```

No vector, o lake é `lake/<collection>/dt=YYYY-MM-DD/part-<epoch>-<pid>-<seq>.parquet`
(layout particionado da própria biblioteca).

## 2. CLI comum

```
omnimind-<modulo>-service [OPÇÕES]
  --ticks N          número de ciclos (0 = infinito; padrão 0)
  --interval-ms MS   espera entre ciclos (padrão 1000)
  --state-dir PATH   diretório de estado
  --once             um ciclo e sai
  --status           imprime JSON de status e sai, SOMENTE LEITURA
  -h, --help         ajuda
```

Exit codes: `0` sucesso/SIGTERM/SIGINT, `1` erro fatal, `2` uso inválido.
`--status` recusa qualquer outra flag além de `--state-dir`; com o serviço
vivo ele **não abre o WAL** (evita criar `-shm`) e usa `metrics.json` como
fonte; com o serviço parado abre `file:...?immutable=1` (leitura sem escrita)
e enriquece com contagens do DB.

Flags específicas:

| Serviço | Flags |
|---|---|
| ternary | `--deadzone SIGMA` (TRMU, padrão 1.0), `--fault-sigma S` (padrão 3.0), `--membrane-dim N` (64), `--ema-alpha A` (0.2) |
| septenary | `--seed N` (0x5E97E4A21337CAFE), `--batch-size N` (4), `--shadow-deadzone D` (0.1), `--embedding-dim N` (64), `--ema-alpha A` |
| vector | `--collection NAME` (`omnimind_machine`), `--dim N` (32; 15..135), `--topk K` (3), `--trmu-threshold T` (0.15), `--ema-alpha A` |

## 3. Leitura da máquina (comum aos três)

`telemetry::collect(&mut CpuMeter)` lê, a cada ciclo:

| Canal | Fonte |
|---|---|
| `cpu_busy`, `cpu_user`, `cpu_system`, `cpu_iowait`, `cpu_irq`, `cpu_softirq`, `cpu_steal` | `/proc/stat` (delta de jiffies entre ciclos; a amostra não avança se não houve jiffies) |
| `mem_used`, `mem_available`, `mem_cached`, `mem_dirty` | `/proc/meminfo` |
| `load1_per_core`, `load5_per_core` | `/proc/loadavg` |
| `procs_blocked` | `/proc/stat` (`procs_blocked`; **não** é o último campo do loadavg, que é `last_pid`) |
| `pressure_cpu_some` | `/proc/pressure/cpu` (`some avg10`) |
| GPU (`utilization.gpu`, `memory.used/total`, `temperature.gpu`) | `nvidia-smi` — opcional; ausência vira `null` + `gpu_error`, **não** degrada |

`Telemetry::activation()` compõe um escalar `[0,1]` (CPU 45 %, GPU 20 %,
carga por núcleo 20 %, PSI 15 %, renormalizado pelas fontes presentes) usado
como entrada dos módulos septenário e vetorial.

**Baseline local.** Cada canal tem `Baseline { ema, var, samples }` em
`channel_baseline` (ternary/vector) ou `drive_baseline` (septenary), com
`alpha` configurável. O z-score é `(valor − ema)/σ`, com σ = `max(√var, 5 %·|ema|)`
e clamp em ±12σ — piso relativo para não amplificar ruído de quantização de
`/proc`. Primeira amostra de um canal define a baseline (z=0, TRMU), e o
número de canais em warm-up é publicado (`baseline_warmup_channels`).

## 4. `omnimind-ternary-service`

### 4.1 Ciclo

1. Lê os 15 canais e converte cada um em `Trit` por z-score vs baseline local
   (`--deadzone`, TRMU é estado de primeira classe).
2. Conta trits `{-1,0,+1}`, calcula fração TRMU, entropia de Shannon (bits) e
   **checksum em base 3 balanceada** `Σ t_i·3^i`.
3. Empacota os 15 trits (+3 TRMU de padding) em 3 `Tryte` de 6 trits e relê
   cada palavra (`try_to_trits`) — round-trip obrigatório.
4. **Hamming `[7,4,3]`** sobre 7 grupos de canais: o word recebido são as
   flags de fault (`|z| > --fault-sigma`); `diagnose_7_channels` localiza a
   falha, `decode_hamming_7_4` corrige, a síndrome residual é verificada e o
   par `encode_hamming_7_4 → decode_hamming_7_4` é autotestado no ciclo.
5. **Hamming `[15,11,3]`** sobre os 15 setores (`diagnose_15_sectors`).
6. **Kleene TUF/TRMU**: agrega os 7 grupos com `k_and`/`k_or`/`consensus` e
   verifica as leis (involução, De Morgan, absorção, consenso) sobre os trits
   do ciclo — violação = ciclo degradado.
7. **Membrana**: `encode_trits_to_f32(dim, l2_normalize=true)` e
   `decode_f32_to_trits` com limiar na metade da amplitude; fidelidade de
   round-trip tem de ser 1.0.
8. Persiste `ternary_cycles` + 18 linhas em `service_metrics`; escreve a
   partição Parquet do ciclo e a relê (round-trip exato de `checksum`,
   `trits`, `syndrome7`).

Status `operational` só com ≥ 12 canais medidos e invariantes ok; caso
contrário `degraded` com `domain.degraded_reasons`.

### 4.2 Banco (`state.sqlite`)

| Tabela | Conteúdo |
|---|---|
| `service_runs` | `run_id`, `started_at`, `ended_at`, `status`, `build` |
| `service_metrics` | `ts`, `cycle`, `key`, `value`, `text_value` (18 linhas/ciclo) |
| `service_state` | `run_id`, `pid`, `journal_mode`, `cycles_total`, `last_*` |
| `channel_baseline` | 15 canais com `ema`, `var`, `samples` |
| `ternary_cycles` | ciclo completo (contagens de trits, entropia, checksum, síndromes, fidelidade, parquet, motivo) |

### 4.3 Parquet

`parquet/ternary_cycles/dt=.../run=.../part-NNNNNN.parquet`, uma linha por
ciclo, schema `omnimind-ternary-cycle/v1`, Snappy, escrita atômica.

### 4.4 `metrics.json` (domain)

`substrate` (canais vistos, deadzone, baseline local), `channels` (valor,
z-score, trit, amostras, fonte por canal), `trits` (contagens, TRMU, entropia,
checksum, string), `ecc7`, `ecc15`, `groups`, `kleene`, `membrane`, `trytes`,
`machine` (CPU/RAM/load/PSI/GPU + `gpu_error`), `parquet`, `degraded_reasons`,
`run`.

## 5. `omnimind-septenary-service`

### 5.1 Ciclo

1. Ativação da máquina → sinal `[-1,1]` = desvio da ativação contra a EMA local
   dividido por 3σ (primeiro ciclo sem histórico ⇒ sinal 0, TRMU).
2. `SeptenaryNavigator::run_cycle(sinal)` executa os **7 passos reais**:
   encode RSI, projeção simbólica, rotação imaginária (θ=0.2), acoplamento
   RSI→Thermo, seleção de política por Born, atualização de desejo,
   dissipação/decoerência; ciclo 14 = `MESO`, 21 = `MACRO` (reset simbólico).
3. `ParallelSeptenaryNavigator` roda `--batch-size` unidades com sinais
   derivados de canais reais (sinal composto, CPU centrada, RAM centrada,
   PSI); as ações do batch vão para o snapshot.
4. Mede: `‖RSI‖²`, `‖Thermo‖²`, Σ Born, `born_max`, entropias de Shannon do
   RSI e do ququart, sombra ternária de 7 níveis (`to_ternary_shadow`,
   deadzone), membrana `float32` (`to_membrane_embedding`) e membrana ternária
   (`to_ternary_membrane`).
5. Invariantes verificados a cada ciclo: `‖RSI‖²=1`, `‖Thermo‖²=1`, `ΣBorn=1`,
   `0<born_max≤1` (atol 1e-9). Violação = `degraded` + motivo.
6. Persiste `septenary_cycles` + 20 linhas em `service_metrics`, escreve e
   relê a partição Parquet do ciclo.

### 5.2 Banco

`service_runs`, `service_metrics`, `service_state`, `drive_baseline`
(ativação EMA), `septenary_cycles` (ação, tipo de ciclo, 7 amplitudes,
entropias, born_max, sombra, membranas, batch, invariantes, parquet, motivo).

O `--status` publica `db.actions` e `db.cycle_types` (histogramas
`GROUP BY` sobre o DB — ação e tipo de ciclo por run acumulado).

### 5.3 Parquet

`parquet/septenary_cycles/dt=.../run=.../part-NNNNNN.parquet`,
schema `omnimind-septenary-cycle/v1`, uma linha por ciclo.

## 6. `omnimind-vector-service`

### 6.1 Política: Parquet-first, sem Qdrant

O serviço instancia apenas `ParquetVectorStore`:

- corpus persistente em `lake/<collection>/dt=*/part-*.parquet` (append-only,
  escrita atômica da biblioteca);
- no startup recarrega o corpus com `load_partitioned_dir` — o corpus
  **sobrevive a reinícios** e cresce por máquina;
- `dual_store.rs`/Qdrant não é importado pelo serviço; `metrics.json` declara
  `domain.storage.qdrant = "not_used"`.

### 6.2 Ciclo

1. Lê os 15 canais e converte em z-scores vs baseline local.
2. Compõe embedding `f32[--dim]`: `tanh(z/3)` dos canais + produtos pairwise
   `t_i·t_j` (não linearidade real), normalizado em L2. Vetor nulo/infinito é
   **rejeitado** (nunca grava vetor degenerado) e o ciclo é `degraded`.
3. Insere o registro (`id = <run_id>:c<cycle>`, payload com a telemetria do
   ciclo) e grava a partição Parquet; **relê a partição** e compara id, dim e
   todos os bits do vetor (round-trip obrigatório).
4. Consulta o corpus com `search_cosine` (f32 exato) e `search_ternary`
   (deadzone TRMU), com `k = min(--topk, corpus_efetivo)`; mede latência (µs),
   top-1 de cada busca e `recall@k` = `|ternário ∩ exato| / k`.
5. Mede a fração de trits não nulos da consulta
   (`decode_f32_to_trits`), o tamanho do lake (partições/bytes) e publica.

No primeiro run, a baseline é “primed” com uma amostra real desta máquina
antes do ciclo 1 (necessário porque um z-score sem baseline gera vetor nulo).

### 6.3 Banco

`service_runs`, `service_metrics`, `service_state`, `channel_baseline`,
`vector_cycles` (corpus, k, top-1 cosine/ternário, recall, latências, TRMU,
round-trip, partes/bytes, motivo) e `vector_records` (id, ciclo, dim, norma,
caminho da partição, payload).

## 7. Métricas publicadas (schema do contrato)

Todos publicam o documento mínimo de `RUNTIME_CONTRACT.md` §2 — `service`,
`status`, `pid`, `started_at`, `updated_at`, `build`, `state_dir`, `db_path`,
`cycles_total`, `cycles_ok`, `cycles_failed`, `last_cycle`, `last_success`,
`last_error`, `domain` — mais `schema_version = omnimind-runtime-metrics/v1`.
Invariante de honestidade: `status=operational` ⇒ `domain.degraded_reasons`
vazio (o mesmo gate do `scripts/omnimind_runtime_doctor.py`).

## 8. Testes e aceitação

Cada crate tem testes de unidade do serviço (CLI, invariantes, DB, status
somente leitura, 2 runs com retomada) **e** um teste de processo real
(`tests/service_bin.rs`) que executa o binário compilado:

- `--ticks 3 --interval-ms 50`: exit 0, `cycles_total=3`, 3 linhas na tabela
  de domínio, 3 partições Parquet, `metrics.json` válido;
- `--status` em diretório vazio: `status=absent`, sem criar arquivos;
- `--status` após run: `read_only=true`, `writes=0`, contagens do DB,
  `journal_mode=wal`, sem criar arquivos;
- SIGTERM no modo infinito: exit **0**, `domain.run.stopped_by_signal=true`,
  `service_runs.status='stopped'`;
- `--once`: um ciclo/uma partição.

```bash
export CARGO_TARGET_DIR=/tmp/omnimind/target-agent-k
cargo build --release -p omnimind-ternary --bin omnimind-ternary-service
cargo build --release -p omnimind-septenary --bin omnimind-septenary-service
cargo build --release -p omnimind-vector --bin omnimind-vector-service
cargo test -p omnimind-ternary -p omnimind-septenary -p omnimind-vector

for s in ternary septenary vector; do
  /tmp/omnimind/target-agent-k/release/omnimind-$s-service \
    --ticks 3 --interval-ms 50 --state-dir /tmp/omnimind/run/$s
done
```

## 9. Limites conhecidos

- **Kernel-space** (`/proc/omnimind`, `.ko`, eBPF) não roda neste container;
  nada aqui depende disso. A leitura de máquina é `/proc` + `nvidia-smi`.
- **GPU**: os três módulos funcionam sem GPU; ausência vira `null` + motivo em
  `domain.machine`, sem degradar o status.
- **Qdrant**: fora do caminho nativo; o serviço vetorial não o aciona e o
  `metrics.json` registra `qdrant: not_used`.
- **Retenção**: nada é podado; o DB e o lake acumulam por design (poda fica
  para `--keep` numa onda futura, como prevê o contrato).

## 10. Evidência desta VM (2026-12-12)

Ambiente: container Linux, 12 núcleos lógicos, GPU L4 visível via `nvidia-smi`,
`CARGO_TARGET_DIR=/tmp/omnimind/target-agent-k`, `rustc 1.100.1`.

**Build release** — três binários, exit 0:

```
/tmp/omnimind/target-agent-k/release/omnimind-ternary-service    15,794,768 B
/tmp/omnimind/target-agent-k/release/omnimind-septenary-service  15,807,752 B
/tmp/omnimind/target-agent-k/release/omnimind-vector-service     16,033,240 B
```

**Testes** (`cargo test`, exit 0 em todos):

| Crate | Unidade | Testes de processo (`tests/service_bin.rs`) | Outros | Total |
|---|---|---|---|---|
| ternary | 25 | 4 | — | 29 |
| septenary | 15 | 4 | — | 19 |
| vector | 20 | 5 | 6 (`audit_findings`) | 31 |

**Smoke `--ticks 3 --interval-ms 50`** (binários release, state dirs do
manifesto):

| Serviço | Status | `cycles_total` | Tabela de domínio | `service_metrics` | Parquet |
|---|---|---|---|---|---|
| ternary | operational | 3 | `ternary_cycles` = 3 | 54 | 3 partições / 25.704 B |
| septenary | operational | 3 | `septenary_cycles` = 3 | 60 | 3 partições / 24.504 B |
| vector | operational | 3 | `vector_cycles` = 3, `vector_records` = 3 | 51 | 3 parts / 13.703 B |

`journal_mode = wal` nos três; `channel_baseline` = 15 (ternary/vector),
`drive_baseline` = 1 (septenary).

Amostras reais do ciclo 3 (ternary): 15/15 canais, `trits="++++0+000000000"`,
TRMU 0.667, entropia 0.918 bits, checksum −229, `ECC7 syndrome=1` com correção
e autoteste ok, `ECC15 syndrome=4` (4 setores com fault), leis de Kleene ok,
fidelidade da membrana 1.0, `cpu_busy=0.627`, `mem_used=0.226`,
`pressure_cpu=0.190`, GPU 73 %/78 °C lidos de verdade.

Amostras (septenary): ação `WAIT_FOR_INPUT`, `MESO` no ciclo 14 / `MACRO` no 21
(verificado em teste), `‖RSI‖²=1.0`, `‖Thermo‖²=1.0`, ΣBorn=1, `born_max=0.912`,
sombra `-+-+---`, membrana 1.4142135 (Σ|amp|²=2) e ternária 1.0.

Amostras (vector): corpus 3/3, `k=3`, `cosine_top1=1.0`,
`ternary_top1=1.0`, `recall@3=1.0` (3/3 hits em comum), latências
cosine 6.5 µs / ternária 4.1 µs, TRMU 0.219, round-trip de partição ok,
`qdrant=not_used`, 3 parts / 13.703 B.

**SIGTERM** (`--ticks 0`, 9 ciclos antes do sinal): exit **0** nos três;
`domain.run.status="stopped"`, `stopped_by_signal=true`, métricas finais
gravadas (ex.: `ternary_cycles` = 9 no run interrompido).

**`--status`**: exit 0, `read_only=true`, `writes=0`, contagens do DB
(`service_metrics`/tabela de domínio), `journal_mode=wal`, e a listagem do
`state-dir` é idêntica antes/depois (teste automatizado compara os nomes de
arquivo; nenhum `-wal`/`-shm` é criado pela leitura).
