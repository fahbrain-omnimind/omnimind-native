# Runtime: affect, bayesian e consciousness (onda 2)

Serviços de runtime dos crates `omnimind-affect`, `omnimind-bayesian` e
`omnimind-consciousness`, conforme `docs/design/RUNTIME_CONTRACT.md`. Cada crate vira
processo próprio, com banco SQLite WAL por máquina, `metrics.json` atômico,
partição Parquet por ciclo e testes de processo real.

- Fonte de verdade operacional: `omnimind-native` + banco local da máquina.
- Sem Qdrant; sem baseline do i5; sem stub no caminho principal.
- Cada máquina grava o próprio estado em `$OMNIMIND_RUN_ROOT/<serviço>/`.
- `build` publicado no `metrics.json` é o SHA curto do git (injetado por
  `build.rs` em `OMNIMIND_BUILD_SHA`).

## 1. Forma comum dos três serviços

| Item | Valor |
|---|---|
| Binário | `crates/<crate>/src/bin/omnimind-<módulo>-service.rs` (autobin) |
| CLI | `--ticks N`, `--interval-ms MS`, `--state-dir PATH`, `--once`, `--status` |
| Estado | `$OMNIMIND_RUN_ROOT/<módulo>/` (`state.sqlite`, `metrics.json`, `parquet/`) |
| SQLite | WAL (`journal_mode=wal`), `synchronous=NORMAL`, `busy_timeout=5000` |
| Tabelas mínimas | `service_runs`, `service_metrics`, `service_state` + domínio |
| Métricas | `metrics.json` atômico (`.tmp` + `fsync` + `rename` + `fsync` do dir) |
| Sinais | SIGTERM/SIGINT → grava métricas finais, `status=stopped`, exit 0 |
| `--status` | lê `metrics.json` + SQLite `immutable=1`; `read_only=true`, `writes=0` |

Defaults do manifesto (`runtime/manifest.yaml`): `--ticks 0 --interval-ms 1000`.

## 2. `omnimind-affect-service`

**Ciclo real (nada de stub).** Lê 20 canais da máquina (`/proc/stat`,
`/proc/meminfo`, `/proc/loadavg`, `/proc/pressure/{cpu,memory}`,
`procs_blocked`, cgroup v2 e `nvidia-smi` opcional), converte cada canal em
intensidade `[0,1]` e em z-score contra a **baseline EMA local** (tabela
`affect_baseline`, sem baseline importado), e roda a álgebra do crate:

1. `classify_affect_trit`: `Pos` = ativa (z > threshold), `Neg` =
   presente/suprimida, `Zero` = ausente (TRMU) — 18 afecções basais (Dunker).
2. 12 afecções solerianas por `soler_product_neg_third` e
   `soler_passion_verdict` sobre os trits basais (fórmula publicada no domínio).
3. 6 flags de cabeçalho (`EthicalState` presente/potencial/ausente, veredito de
   paixão, `k_and`/`k_or` globais).
4. `PsychoAffectiveTrytes::pack` (3 Tryte basais + 2 solerianos + 1 header) com
   round-trip `to_trits`/`try_to_trits` obrigatório.
5. Panksepp 7 sistemas (SEEKING…PLAY) com faults por z e Hamming `[7,4,3]`
   (`diagnose_panksepp_7`), incluindo autoteste encode/decode.
6. `AffectFrame28` via `normalize_affect_frame_28d` (exatamente 28 posições;
   posição sem medição vira `0.0` **pelo contrato** e a contagem fica explícita
   em `domain.frame28.absent_dims`).
7. Membrana `float32` (`to_membrane_embedding` → `decode_f32_to_trits`) com
   fidelidade de round-trip publicada (observada 1.000).
8. Leis de Kleene verificadas sobre os 36 trits; violação degrada o ciclo.

**Flags extras:** `--threshold SIGMA` (1.0), `--fault-sigma S` (3.0),
`--membrane-dim N` (64), `--ema-alpha A` (0.2).

**SQLite:** `affect_baseline` (baseline EMA por afecção), `affect_cycles`
(uma linha por ciclo com trits, síndrome, frame28, JSON de Panksepp, Parquet e
motivo).

**Parquet:** `parquet/affect_cycles/dt=YYYY-MM-DD/run=<run>/part-<ciclo>.parquet`,
schema `omnimind-affect-cycle/v1`, escrita atômica e leitura de volta no mesmo
ciclo (`domain.parquet.verified_roundtrip`).

**Status:** `operational` com ≥14/20 canais e invariantes verdes; `degraded`
com motivo explícito (canais ausentes, violação de Kleene/Tryte/membrana/frame,
falha de Parquet).

## 3. `omnimind-bayesian-service`

**Ciclo real.** Série multivariada de 8 canais da máquina
(`cpu_busy`, `cpu_user`, `cpu_system`, `cpu_iowait`, `mem_used`,
`load1_per_core`, `pressure_cpu_some`, `pressure_mem_some`). Antes do 1º ciclo
o serviço faz **aquecimento real** (`--warmup-samples 24`, `--warmup-interval-ms 25`)
gravando as amostras em `signal_rows`; nenhuma amostra é sintética.

1. Janela de `--window` (64) linhas completas; colunas padronizadas na própria
   máquina.
2. `PcaProjector::fit` (nalgebra SVD) com `--components` (3).
3. Modelo linear-gaussiano `x ~ N(W r + b, I/tau_x)` montado a partir dos
   loadings; `compute_exact_elbo` (com `-D/2·ln(2π/τx)`) e
   `compute_laplace_evidence` (Woodbury + Cholesky) — invariante obrigatória
   `ELBO ≤ log p(x)`.
4. `compute_gaussian_phi_star` (Φ* de multi-informação) e
   `compute_oizumi_phi_star` (VAR(1) + MIP) sobre a série padronizada.
5. `compute_granger_var_p` em 5 pares causais, `compute_transfer_entropy_gaussian`
   e `compute_cross_prediction_pair` (R², Pearson, MI normalizada).
6. `bayesian_risk_decide` sobre 3 ações (`manter`, `reduzir_amostragem`,
   `pausar`) com risco base vindo da máquina (PSI/CPU) e aversão × incerteza
   epistêmica; `normalize_embedding_and_variance` para a embedding latente.

**Flags extras:** `--window N` (64), `--components K` (3), `--warmup-samples N`
(24), `--warmup-interval-ms MS` (25).

**SQLite:** `signal_rows` (amostras reais, fase `warmup|cycle`),
`model_state` (`pca_k`, `phi_star_nats`, `tau_x`), `bayesian_cycles` (uma linha
por ciclo com ELBO/evidência/Φ*/Granger/TE/risco e JSON completo).

**Parquet:** `parquet/bayesian_cycles/...`, schema `omnimind-bayesian-cycle/v1`.

**Status:** `operational` com janela ≥12, ELBO/evidência/Φ* calculados e ≥1 par
de Granger; `degraded` com motivo (janela curta, Cholesky, covariância não SPD,
ELBO > evidência). Valores indisponíveis viram `null` + `reason`.

## 4. `omnimind-consciousness-service`

**Ciclo real.** 12 canais da máquina (`/proc/stat`, `/proc/meminfo`,
`/proc/loadavg`, PSI). Aquecimento real (`--warmup-samples 24`) alimenta
`channel_stats` (Welford persistido) e semeia o envelope de Φ com o Φ da janela
de aquecimento (sem gravar ciclo).

1. `RunningStats`/`RunningNormalizer` (Welford) por canal; z-scores da janela.
2. `SharedWorkspaceCore` com uma embedding por módulo/canal (últimos 16
   z-scores), poda TTL e `analyze_vector_complexity` por módulo.
3. R² de cross-predição par a par + `compute_realization_metrics`
   (`meaning_density`, `production_entropy`, `negative_synergy`,
   `realization_factor`).
4. Φ = multi-informação gaussiana da janela (Cholesky local, ridge `1e-6`);
   `normalize_phi_unit_aware("nats", 15)`; `MetricEnvelope` com
   `MeasurementStatus` (Measured→`POS`, Stale→`TRMU`, Absent→`NEG`).
   Quando Φ > 15 nats o ratio satura em 1.0 — o valor bruto em nats continua
   publicado e `domain.phi.saturated_0_1`/`scale_bound_hit` deixam isso explícito.
5. `validate_calibration_gate` (ECE/Brier/temperatura) sobre o histórico de Φ;
   com n<4 devolve `null` + motivo (aquecimento), sem inventar valor.
6. `compute_polyphonic_federation_coherence` sobre as bandas dos 12 módulos.
7. `PotencyBoot` sobre os pesos |z| dos módulos (`alpha`, CV antes/depois),
   `convert_phi_unit_value` (nats→bits) e `PHI_NATS_ABSOLUTE_CEILING` como teto.

**Flags extras:** `--window N` (64), `--warmup-samples N` (24),
`--warmup-interval-ms MS` (25), `--potency-alpha A` (0.15), `--embedding-dim N`
(16).

**SQLite:** `signal_rows`, `channel_stats` (count/mean/m2 de Welford),
`phi_stats` (envelope), `phi_history` (um registro por ciclo com Φ),
`workspace_modules` (embedding/complexidade/TTL), `consciousness_cycles`.

**Parquet:** `parquet/consciousness_cycles/...`, schema
`omnimind-consciousness-cycle/v1` (campos opcionais preservados como nulos).

**Status:** `operational` com ≥10/12 canais, janela ≥8 e Φ calculado;
`degraded` com motivo (janela curta, covariância não SPD, Φ acima do teto).

## 5. Contrato atendido (checklist)

- [x] `cargo build --release -p <crate> --bin omnimind-<módulo>-service` = 0.
- [x] `cargo test -p <crate>` = 0 (lib + testes de processo em `tests/service_bin.rs`).
- [x] Smoke `--ticks 3 --interval-ms 50`: 3 linhas na tabela de domínio e em
      `service_metrics`, `metrics.json` com `cycles_total=3` e 3 partições Parquet.
- [x] `--status` exit 0, JSON válido, `read_only=true`, `writes=0`, sem criar
      arquivos no `state_dir`.
- [x] SIGTERM no modo infinito encerra com 0, `run.status=stopped`,
      `stopped_by_signal=true` e métricas finais gravadas.
- [x] SQLite WAL + `synchronous=NORMAL` (verificado por `PRAGMA`).
- [x] Sem Qdrant, sem baseline i5, sem stub; ausência sempre vira `null`/`degraded`
      com motivo.
- [x] `metrics.json` atômico e `build` com SHA do git.

## 6. Evidência real (12/12/2026, VM L4, container)

### Build release

```
$ CARGO_TARGET_DIR=target cargo build --release \
    -p omnimind-affect --bin omnimind-affect-service \
    -p omnimind-bayesian --bin omnimind-bayesian-service \
    -p omnimind-consciousness --bin omnimind-consciousness-service
    Finished `release` profile [optimized] target(s) in 2m 50s   (exit 0)
-rwxr-xr-x 15863200 omnimind-affect-service
-rwxr-xr-x 16018744 omnimind-bayesian-service
-rwxr-xr-x 15932136 omnimind-consciousness-service
```

### Testes

```
omnimind-affect:        19 lib + 4 bin = 23   (0 failed)
omnimind-bayesian:      37 lib + 4 bin = 41   (0 failed)
omnimind-consciousness: 24 lib + 4 bin = 28   (0 failed)
total: 92 testes, 0 falhas
```

### Smoke 3 ciclos (release, state dirs canônicos)

```
$ omnimind-affect-service --ticks 3 --interval-ms 50 --state-dir $OMNIMIND_RUN_ROOT/affect
cycle=3 status=operational channels=17 basal=--------+-----+--0 soler=-----0------ panksepp=0
frame28_norm=3.052 fidelity=1.000 parquet_ok=true
run encerrado status=operational ciclos=3 ok=3 falhas=0 parquet_partitions=3  (exit 0)

$ omnimind-bayesian-service --ticks 3 --interval-ms 50 --state-dir $OMNIMIND_RUN_ROOT/bayesian
warmup_samples=24
cycle=3 status=operational window=26 k=Some(3) elbo=-26.072 log_ev=-24.600 phi_star=6.6132
granger_ok=Some(5) risk=Some("reduzir_amostragem") parquet_ok=true
run encerrado status=operational ciclos=3 ok=3 falhas=0 parquet_partitions=3  (exit 0)

$ omnimind-consciousness-service --ticks 3 --interval-ms 50 --state-dir $OMNIMIND_RUN_ROOT/consciousness
warmup_samples=24 channel_stats=12 (Welford local) phi_seed=Some(...)
cycle=3 status=operational channels=12 window=26 phi_nats=22.0053 phi_env=measured
coherence=0.815 realization=0.413 parquet_ok=true
run encerrado status=operational ciclos=3 ok=3 falhas=0 parquet_partitions=3  (exit 0)
```

### Banco, métricas e Parquet

```
affect:        journal_mode=wal synchronous=2
  service_runs=1 service_state=7 service_metrics=57 affect_cycles=3 affect_baseline=18
  metrics.json: status=operational cycles_total=3 cycles_ok=3 last_cycle=3 build=d577ee525cf7
  parquet: 3 arquivos em parquet/affect_cycles/dt=2026-12-12/run=.../part-00000{1,2,3}.parquet
  domain: basal=18 soler=12 trytes=6 frame28.dim=28 frame28.norm=3.052
          membrane.roundtrip_fidelity=1.0 panksepp.syndrome=0

bayesian:      journal_mode=wal synchronous=2
  service_runs=1 service_state=7 service_metrics=60 signal_rows=27
  model_state=3 bayesian_cycles=3
  metrics.json: status=operational cycles_total=3 last_cycle=3
  domain: pca.k=3 pca.var_explained=1.0 elbo=-26.072 log_evidence=-24.600
          elbo<=log_evidence=true phi*=6.6132 oizumi=0.0 granger_pairs_ok=5
          granger_min_p=0.524 te_max=0.0094 risk=reduzir_amostragem margin=0.3649
  parquet: 3 arquivos em parquet/bayesian_cycles/dt=2026-12-12/run=...

consciousness: journal_mode=wal synchronous=2
  service_runs=1 service_state=7 service_metrics=51 signal_rows=27
  channel_stats=12 phi_stats=1 phi_history=3 workspace_modules=12 consciousness_cycles=3
  metrics.json: status=operational cycles_total=3 last_cycle=3
  domain: phi.nats=22.0053 phi.normalized=1.0 (saturado em 15 nats; bruto publicado)
          phi.envelope=measured phi.trit=POS coherence.full=0.8146
          federation_state=federated_multiplicity_operational
          realization_factor=0.4127 modules=12 calibration.ece=null (n<4)
  parquet: 3 arquivos em parquet/consciousness_cycles/dt=2026-12-12/run=...
```

### `--status` somente leitura

```
affect:        exit 0 status=operational read_only=true writes=0 cycles=3
               tables={service_runs:1, service_metrics:57, affect_cycles:3, affect_baseline:18}
bayesian:      exit 0 status=operational read_only=true writes=0 cycles=3
               tables={..., signal_rows:27, bayesian_cycles:3}
consciousness: exit 0 status=operational read_only=true writes=0 cycles=3
               tables={..., channel_stats:12, phi_history:3, workspace_modules:12, consciousness_cycles:3}
journal_mode=wal em todos; nenhum arquivo criado no state_dir pelo --status.
```

### SIGTERM (modo infinito)

```
affect        sigterm_exit=0 cycles=4 run_status=stopped stopped_by_signal=True
bayesian      sigterm_exit=0 cycles=3 run_status=stopped stopped_by_signal=True
consciousness sigterm_exit=0 cycles=3 run_status=stopped stopped_by_signal=True
```

## 7. Limitações explícitas (honestidade operacional)

- **GPU ausente (fallback)**: em hosts sem `nvidia-smi`, canais de GPU viram
  `null` com motivo (`gpu_error`) e não degradam o ciclo (afecções dependentes
  ficam em TRMU). Na VM L4 atual, `nvidia-smi` está ativo (`gpu_error: null`).
- **Canais estáveis**: em janelas curtas, Granger/Transfer Entropy podem dar
  p-valores altos ou TE≈0; o valor é real, não significância. `min_p` e
  `te_max_nats` ficam publicados como estão.
- **Φ saturado**: Φ de multi-informação > 15 nats satura o ratio normalizado em
  1.0; o valor bruto em nats permanece a fonte. `saturated_0_1=true`.
- **Calibração**: com menos de 4 ciclos de histórico o gate de calibração é
  `null` com motivo (aquecimento), nunca um ECE inventado.
- **Oizumi Φ***: pode ser 0.0 quando a MIP separa o sistema sem ganho de
  informação; isso é resultado, não falha.
- **Kernel-space / eBPF**: fora do escopo (container sem CAP_SYS_MODULE);
  ver `docs/design/QEMU_TCG_NO_KVM.md`.
- **Baseline**: sempre EMA local persistida; nenhum baseline do i5.

## 8. Arquivos desta entrega

Crates (posse exclusiva):

```
crates/omnimind-affect/
  Cargo.toml (deps de runtime)  build.rs (SHA)  src/lib.rs (módulos)
  src/telemetry.rs  src/snapshot.rs  src/service.rs
  src/bin/omnimind-affect-service.rs  tests/service_bin.rs
crates/omnimind-bayesian/
  Cargo.toml  build.rs (SHA + BLAS)  src/lib.rs (módulos)
  src/telemetry.rs  src/snapshot.rs  src/service.rs
  src/bin/omnimind-bayesian-service.rs  tests/service_bin.rs
crates/omnimind-consciousness/
  Cargo.toml  build.rs (SHA)  src/lib.rs (módulos)
  src/telemetry.rs  src/snapshot.rs  src/service.rs
  src/bin/omnimind-consciousness-service.rs  tests/service_bin.rs
docs/RUNTIME_AFFECT_BAYESIAN_CONSCIOUSNESS.md (este documento)
```

Não foram alterados `Cargo.toml` raiz, `runtime/manifest.yaml`, outros crates,
nem feitos commit/push. `Cargo.lock` foi atualizado pelo Cargo ao resolver as
dependências de runtime adicionadas nos crates possuídos.
