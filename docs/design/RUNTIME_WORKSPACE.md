# Runtime — `omnimind-workspace-service` (Shared Workspace + OMNIHOT1)

Serviço de runtime do `crates/omnimind-workspace-core` + `crates/omnimind-shm`
conforme [`docs/design/RUNTIME_CONTRACT.md`](RUNTIME_CONTRACT.md). Não é lib nem stub:
é um processo de longa duração com banco, métricas, frame de memória
compartilhada, status somente-leitura e encerramento gracioso.

## 1. Forma

- Binário: `crates/omnimind-workspace-core/src/bin/omnimind-workspace-service.rs`
  (autobin, `Cargo.toml` raiz intocado).
- Corpo reutilizável (testável em processo):
  `crates/omnimind-workspace-core/src/service.rs`
  (`ServiceConfig`, `WorkspaceService`, `status_report`, manipulação de Sinais).
- Dependência acrescentada apenas no crate possuído:
  `omnimind-shm` (path) — usada para **verificar** o frame com
  `read_omnihot1_file`, o mesmo leitor do guest/QEMU.

### CLI

| Flag | Default | Efeito |
|---|---|---|
| `--ticks N` | `0` (infinito) | executa N ciclos e sai |
| `--interval-ms MS` | `1000` | espera entre ciclos (interrompível) |
| `--state-dir PATH` | `$OMNIMIND_RUN_ROOT/workspace` | estado do serviço |
| `--once` | — | equivale a `--ticks 1` |
| `--status` | — | imprime JSON e sai **sem escrever** |
| `--shm-path PATH` | `/dev/shm/omnimind_workspace.bin` | região OMNIHOT1 |
| `--shm-max-bytes N` | `8388608` (8 MiB) | tamanho da região |
| `--embedding-dim N` | `256` | dimensão latente |
| `--proc-organs-root PATH` | `/proc/omnimind` | órgãos de kernel |
| `--monitor-dir PATH` | `data/monitor` | SQLite dos bueiros/laterais |
| `--runtime-config-dir PATH` | `runtime_config` | feeds JSON cósmicos |
| `--hf-data-root PATH` | `/content/hf_data` | lake parquet |

Exit codes: `0` serviço/status OK (inclusive SIGTERM/SIGINT), `1` erro fatal,
`2` uso inválido.

## 2. Estado em disco

```
$OMNIMIND_RUN_ROOT/workspace/
├── state.sqlite               # WAL, synchronous=NORMAL (contrato §3)
├── metrics.json               # atômico: metrics.json.tmp + fsync + rename
├── service.json               # config da run (lida por --status, nunca escrita por ele)
├── phi_cache.json             # workspace_dir do SharedWorkspace == state dir
├── phi_cache_runtime.sqlite
├── phi_cache_audit.jsonl
└── projection_384_to_256.f32  # projetor ortogonal persistido pelo workspace
```

Frame: `/dev/shm/omnimind_workspace.bin`, offset `0`, região de 8 MiB.
Layout (`OMNIHOT1`, big-endian):

```
[8B "OMNIHOT1"][4B header_len BE][4B payload_len BE][header_json][gzip payload]
```

`header.payload_sha256` = SHA-256 dos bytes **comprimidos**; o leitor
`omnimind_shm::read_omnihot1_file` revalida magic, tamanhos e SHA antes de
descomprimir. O escritor é `hot_memory::HotMemory` (zero-fill do resto da
região a cada publicação, para não deixar frame velho).

## 3. Banco (`state.sqlite`)

Migrações idempotentes (`CREATE TABLE IF NOT EXISTS`), WAL +
`synchronous=NORMAL`, `busy_timeout=5s`.

| Tabela | Papel |
|---|---|
| `service_runs(run_id, started_at, ended_at, status, build)` | uma linha por execução; `status` = `running` → `completed`/`terminated`/`failed` |
| `service_metrics(ts, cycle, key, value, text_value)` | **uma linha por ciclo** (`key='workspace.cycle'`), `text_value` = resumo JSON completo do ciclo |
| `workspace_snapshots(id, run_id, cycle, ts, …, frame_sha256, frame_verified, modules_json, sources_json, cross_json, degraded_json)` | tabela de domínio; `UNIQUE(run_id, cycle)` preserva runs repetidas |

Cada tick grava exatamente 1 linha em `service_metrics` e 1 em
`workspace_snapshots` — a contagem do smoke é igual ao número de ticks.
`--status` abre o banco `SQLITE_OPEN_READ_ONLY` (com `immutable=1` quando o WAL
está vazio) e não cria nem altera arquivos.

## 4. `metrics.json` (contrato §2)

```json
{
  "service": "omnimind-workspace-service",
  "status": "operational|degraded",
  "pid": 1234,
  "started_at": 1.7e9,
  "updated_at": 1.7e9,
  "build": "<git-sha-curto>",
  "state_dir": "$OMNIMIND_RUN_ROOT/workspace",
  "db_path": ".../state.sqlite",
  "cycles_total": 3, "cycles_ok": 3, "cycles_failed": 0,
  "last_cycle": 3, "last_success": true, "last_error": null,
  "domain": {
    "modules": 2, "module_names": ["host_signal", "workspace_state"],
    "history_size": 6,
    "phi": {"nats": 11.72, "normalized": 0.78, "status": "measured",
            "reason": null, "unit": "nats", "origin": "workspace.calculate_phi_measurement"},
    "psi": {"value": 0.43, "unit": "normalized[0,1]", "origin": "..."},
    "sigma": {"value": 0.25, "unit": "normalized[0,1]", "origin": "..."},
    "cross_prediction": {"source_module": "host_signal", "target_module": "workspace_state", "...": "..."},
    "frame": {"path": "/dev/shm/omnimind_workspace.bin", "offset": 0,
              "region_bytes": 8388608, "frame_bytes": 9922,
              "sha256": "...", "cycle": 3, "module_count": 2,
              "verified": true, "reader": "omnimind_shm::read_omnihot1_file"},
    "hot_memory": {"publishes": 8, "write_failures": 0, "...": "..."},
    "sources": {"kernel_proc_organs": {...}, "cosmic_runtime_signal": {...},
                "lateral_organs": {...}, "critical_sinks": {...},
                "hf_parquet": {...}, "host_telemetry": {...}},
    "degraded_reasons": ["kernel_proc_organs ausente: /proc/omnimind não existe ..."],
    "units": {...}, "origin": {...}
  }
}
```

Regras aplicadas:

- `status=operational` **somente** quando o frame foi verificado e ao menos uma
  fonte primária de módulos existe de fato (órgãos de kernel, bueiros/laterais,
  feeds cósmicos frescos ou lake parquet).
- Sem fonte primária → `degraded`, com `domain.degraded_reasons` listando cada
  ausência e o caminho testado. Quando rodado **isolado** sem `dodecatiad_live`
  ou `mesh.464d`, o smoke reporta `degraded` honestamente; **na VM em produção
  (2026-12-15)** com `omnimind-integration-loop` e `omnimind-mesh` ativos, o
  `workspace` publica **15 módulos** (`12×dodeca.* + host_signal +
  workspace_state + mesh.464d`) e roda como **`status=operational`**
  (`degraded_reasons: []`).
- Φ (`phi.nats`) vem de `calculate_phi_measurement` (integração causal real).
  Sem arestas causais suficientes, `status="absent"` + `reason`
  (`no_causal_edges` / `phi_computed_zero`), nunca um número inventado.
- `build` = `git rev-parse --short=12 HEAD`; se não houver git, `v<crate version>`.

## 5. O que cada tick faz (código real)

1. `SharedWorkspace::advance_cycle()` (Φ → massa gravitacional, publica espelho).
2. Ingestão das fontes reais, cada uma com relatório de disponibilidade:
   `ingest_kernel_proc_organs`, `ingest_cosmic_runtime_signal`,
   `ingest_lateral_organs_feedback` (que inclui
   `synthesize_critical_sinks_feedback`) e varredura do lake parquet
   (`HfMemoryFeeder::discovered_files`).
3. Telemetria de host **real**: `/proc/stat` (delta de jiffies),
   `/proc/loadavg`, `/proc/meminfo`, `/proc/uptime`, cgroup v2
   (`memory.current`/`memory.max`) → módulo `host_signal` (proveniência em
   `metadata.source`; amostra inicial marca `cpu_util` indisponível).
4. Tríade do workspace (`calculate_consciousness_triad` → Φ/Ψ/σ).
5. Módulo `workspace_state` com a tríade medida + ocupação
   (módulos/histórico) — estado real computado, não sintético.
6. `compute_cross_prediction("host_signal", "workspace_state", 128)`
   (só publica quando a janela tem estados suficientes).
7. Re-medida de Φ já com a aresta causal.
8. `publish_hot_memory_mirror(force=true)` → frame OMNIHOT1 → **verificação**
   com `omnimind_shm::read_omnihot1_file` (ciclo, `module_count` e payload
   conferidos; divergência = tick falho).
9. 1 linha em `service_metrics` + 1 em `workspace_snapshots`; `metrics.json`
   atômico.

## 6. Sinais

`SIGTERM`/`SIGINT` são capturados por handlers POSIX instalados em
`service.rs` (sem dependência nova). A espera entre ticks é fatiada em 10 ms,
então o desligamento é imediato: o laço para, `finish()` grava `metrics.json`
final, fecha a run (`ended_at`, `status='terminated'`) e faz
`PRAGMA wal_checkpoint(TRUNCATE)`; o processo sai com **0**.

## 7. `--status` (somente leitura)

Imprime JSON com: `status`, `initialized`, `read_only`, `build`, última run,
contagens por tabela, último snapshot, frame verificado (`cycle`,
`module_count`, `sha256`, `frame_bytes`), `pid`/`pid_alive` e o `metrics.json`
inteiro. Abre o SQLite `READ_ONLY` (ou `immutable=1` com WAL vazio), não
publica frame, não cria `.tmp`, não faz checkpoint. Sem estado → JSON válido
com `initialized=false` e exit `0`.

## 8. Testes

`crates/omnimind-workspace-core/tests/workspace_service.rs` (6 testes):

- `three_ticks_persist_rows_metrics_and_readable_frame` — 3 ticks, schema do
  `metrics.json`, 3 linhas em `service_metrics`, 3 em `workspace_snapshots`,
  run fechada, frame lido por `read_omnihot1_file` e SHA igual ao do banco.
- `status_is_read_only_and_reports_counts` — snapshot de tamanho+mtime de todos
  os arquivos antes/depois de `status_report`; iguais byte a byte.
- `status_on_empty_state_dir_is_json_and_creates_nothing`.
- `second_run_keeps_history_and_cycles_continue` — 2 runs, `UNIQUE(run_id,cycle)`.
- `frame_at_nonzero_offset_is_readable_by_shm_reader` — mailbox em offset 4096.
- `metrics_json_is_atomic_no_tmp_left_behind`.

`crates/omnimind-shm/src/lib.rs` (+2): round-trip write/read com sobrescrita de
3 ciclos em offset não-zero e rejeição de regiões curtas/ inválidas.
Round-trip `OMNIHOT1` já existente em `tests/omnihot1_roundtrip.rs` (4 testes).

## 9. Evidência (reprodução)

```bash
export CARGO_TARGET_DIR=target
cargo build --release -p omnimind-workspace-core --bin omnimind-workspace-service
cargo test -p omnimind-workspace-core
cargo test -p omnimind-shm

BIN=target/release/omnimind-workspace-service
$BIN --ticks 3 --interval-ms 50            # cria $OMNIMIND_RUN_ROOT/workspace
$BIN --status                              # JSON, read-only
python3 - <<'EOF'
import sqlite3, json
c = sqlite3.connect("$OMNIMIND_RUN_ROOT/workspace/state.sqlite")
print(c.execute("select count(*) from service_metrics").fetchone())
print(c.execute("select cycle,frame_cycle,frame_bytes,frame_sha256 from workspace_snapshots").fetchall())
print(json.load(open("$OMNIMIND_RUN_ROOT/workspace/metrics.json"))["cycles_total"])
EOF
```

## 10. Limites conhecidos (honestos)

- Órgãos de kernel (`/proc/omnimind`) não existem neste container: módulo de
  kernel é QEMU guest / i5 (contrato §6-7). O serviço roda `degraded` e diz por
  quê; não simula valores.
- Sem `data/monitor` nem `runtime_config`, os módulos laterais/cósmicos não são
  escritos; `sources.*` registra `available=false` e o motivo.
- `synthesize_critical_sinks_feedback` é chamado via
  `ingest_lateral_organs_feedback` (mesmo gate de escrita), sem duplicar leitura.
