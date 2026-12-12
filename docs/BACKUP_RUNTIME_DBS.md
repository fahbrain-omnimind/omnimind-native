# Backup/restore dos DBs vivos e dos lakes Parquet do runtime (P0)

Escopo: fechar o P0-3 da auditoria (`analysis_i5/vm_design_audit.md` §11 e §6):
o backup privado precisa incluir `/tmp/omnimind/run/*/state.sqlite` e os lakes
Parquet (federação do integration-loop e malha 464D), o restore precisa
reconstruir o *layout de runtime* (não um dump plano) sem sobrescrever dado
vivo, com verificação de SHA-256 e integridade, e o boot da VM precisa de um
script que leia o último run válido do GDrive privado.

Dono: `scripts/omnimind_backup_supervisor.py`,
`scripts/omnimind_backup_restore.py`, `scripts/omnimind_boot_restore.sh`,
`config/backup_supervisor*.json`, `docs/BACKUP_*`.

## 1. O que entra no backup

`config/backup_supervisor.runtime.json` (idêntico ao exemplo versionado) define
quatro fontes `runtime_*` com `tree_root`/`restore_root`, mais as fontes legadas
(`data/monitor`, Erika, relatórios, vetores NPZ) agora `required: false`.

| spec | origem | conteúdo coberto | `restore_root` |
|---|---|---|---|
| `runtime_integration_loop` | `/tmp/omnimind/run/integration-loop` | `state.sqlite` (run DB), `federation/dodecatiad_live.{json,sqlite}`, `federation/parquet/dodecatiad_live/dt=*/part-*.parquet`, `metrics.json` | `integration-loop` |
| `runtime_workspace` | `/tmp/omnimind/run/workspace` | `state.sqlite`, `phi_cache*.{json,sqlite}`, `projection_384_to_256.f32`, `service.json`, `workspace/` | `workspace` |
| `runtime_kernel_core` | `/tmp/omnimind/run/kernel-core` | `state.sqlite` (`engine_metrics`/`engine_cycles`), `metrics.json`, `multilattice/`, `dodecatiad/` | `kernel-core` |
| `runtime_mesh` | `/tmp/omnimind/run/mesh` | `state.sqlite`, `parquet/mesh_cycles/dt=*/run=*/part-*.parquet`, `metrics.json` | `mesh` |

Cada spec `runtime_*` é **obrigatória** (`required: true`): ausência de um run
DB falha o run do backup em vez de produzir um backup parcial silencioso. As
fontes legadas são opcionais porque dependem do ambiente (`data/monitor`,
`erika_live`, vetores).

Exclusões relevantes (em `EXCLUDE_DEFAULTS`):

- `*.sqlite-wal`, `*.sqlite-shm`, `*.sqlite-journal` (e variantes `.db-*`):
  estado transitório de writer. O snapshot consistente já é feito pela SQLite
  backup API, que dobra as páginas commitadas do WAL no arquivo final. Copiar
  WAL/SHM ao lado do DB criaria um snapshot rasgado.
- `*.log` (service/supervisor logs), `*.tmp` (partes Parquet em escrita usam
  `.tmp` + `rename`), `target/`, `.git/`, `__pycache__/`, `*.key`/`*.pem`.
- `federation/dodecatiad_live.jsonl` (exclusão explícita na spec do loop): é um
  espelho append-only de `dodecatiad_snapshots` (SQLite) e de uma part Parquet
  por ciclo. Duplica o que os dois lakes já guardam, cresce sem limite (66 MB
  nesta VM) e faria cada run de 30 min re-redigir 66 MB de texto por nada.
  O `dodecatiad_live.json` (snapshot vivo) e o `.sqlite` continuam no backup.
- `projection_*.f32` (workspace e `integration-loop/workspace`): matriz de
  projeção 384→256 **derivada e determinística** (`StdRng::seed_from_u64(0x0AA1
  ^ dims)`, `workspace-core/src/types.rs:1963-2003`), recriada igual ao subir o
  serviço. Também é binário numérico: o scan de texto em UTF-16/32 gera
  falso-positivo (6 "achados" de IP/token em bytes de float) e o supervisor
  falha fechado — o que é o comportamento correto para binário desconhecido.
  Excluir o artefato derivado é melhor que afrouxar a regra de binário.

## 2. Consistência na captura

- SQLite: `sqlite3.Connection.backup()` a partir de uma conexão
  `file:...?mode=ro` — snapshot transacional; funciona com o serviço escrevendo
  (WAL permite leitor concorrente). O DB copiado fica com `journal_mode=WAL` no
  header, mas sem `-wal`: todas as páginas commitadas estão no arquivo.
- Parquet: os dois writers do runtime são atômicos (`.tmp` + `fsync` +
  `rename`), então uma part lida nunca está parcialmente escrita
  (`federation.rs:819-849`, `mesh/parquet_lake.rs:160-176`). Leitura com 3
  tentativas por part, para o caso de rename durante a leitura.
- JSON: `fs::write` + `rename` no loop; a leitura pega a versão velha ou a
  nova inteira, nunca um arquivo pela metade. O JSONL (espelho append-only) é
  excluído por spec, ver §1.
- Redação antes de sair da máquina: colunas TEXT de SQLite e colunas string de
  Parquet são redesenhadas (`<REDACTED:...>`); a verificação reprova se sobrar
  sensível. Em Parquet, sem `pyarrow` o default é **falhar fechado**; o operador
  pode optar por `allow_parquet_copy_without_pyarrow: true`, e nesse caso a
  entrada do manifesto registra `action=copied_parquet_no_column_redaction` e o
  relatório ganha warning — a garantia mais fraca fica explícita, não fingida.

## 3. Layout do run de backup e `restore_path`

Um run continua sendo:

```
<run>/manifest.json          # schema omnimind-backup-manifest-v1
<run>/_RESTORATION_POINT.json# status=valid só após upload+verificação
<run>/data/<spec>/<árvore>   # árvore preservada sob tree_root (specs tree)
<run>/data/<spec>/<NNNNNN>_<nome>  # specs legadas (plano, sem tree_root)
```

Para cada arquivo de uma spec com `tree_root`, o manifesto grava
`restore_path` = `restore_root` + caminho relativo à origem. Exemplo real:

```
data/runtime_integration_loop/state.sqlite
  -> restore_path: integration-loop/state.sqlite
data/runtime_integration_loop/federation/parquet/dodecatiad_live/dt=2026-12-12/part-....parquet
  -> restore_path: integration-loop/federation/parquet/dodecatiad_live/dt=2026-12-12/part-....parquet
```

`restore_path` é validado na criação (relativo, sem `..`, sem barra invertida,
≤240 chars, sem colisão entre specs) e **de novo no restore** (antes de escrever
qualquer byte). Runs antigos sem `restore_path` continuam restauráveis no layout
legado: o caminho destino é o `path` do manifesto sem o prefixo `data/`.

O manifesto também registra `restore_roots` (lista de roots) e
`counts.restore_files`, então dá para auditar cobertura sem abrir o `data/`.

## 4. Restore: contrato

`scripts/omnimind_backup_restore.py`:

1. Exige `_RESTORATION_POINT.json` com `status=valid` e hash do manifesto igual.
2. Verifica SHA-256 de **cada** arquivo do `data/`, rejeita symlink, arquivo não
   listado, path fora de `data/`, `restore_path` duplicado/inseguro.
3. Target: inexistente (pai existente) ou existente, **vazio**, 0700 e do
   usuário. Nunca sobrescreve. Copia para um staging 0700 irmão do target,
   re-hasheia no staging, move para o target, re-hasheia no destino.
4. Integridade pós-restore: `PRAGMA integrity_check` em cada SQLite (aberto com
   `immutable=1`, para não criar `-wal`/`-shm` na árvore recém-restaurada) e
   metadados de cada Parquet (`num_rows`). Falha de integridade = exit 1 e o
   target não é considerado restaurado.
5. Escreve `_RESTORE_REPORT.json` no target com contagens e integridade.

Exit codes: 0 ok/dry-run; 1 verificação/cópia/integridade; 2 uso/path.

`--latest --source auto|gdrive|local` escolhe o run válido mais novo; `auto`
prefere o GDrive privado (fonte de verdade no boot) e só lista os filhos
diretos do backup root — **nunca** faz varredura recursiva de
`/content/drive`.

## 5. Boot restore (`scripts/omnimind_boot_restore.sh`)

Fluxo (VM, sem systemd):

```
boot do container/VM
  → monta o GDrive privado
  → omnimind_boot_restore.sh            # este script
      1. lista runs válidos no backup root (profundidade 1)
      2. escolhe o mais novo (GDrive primeiro)
      3. verifica manifesto + SHA-256 (--dry-run do restore)
      4. guarda de dado vivo: se <run_root>/*/state.sqlite existe, NÃO sobrescreve
         (exit 0, status=skipped_live_data); com --replace move o run root para
         <run_root>.pre-restore-<ts> antes de restaurar
      5. restaura para <run_root>.boot-restore-<ts>, re-verifica, renomeia para
         <run_root> (mesmo filesystem = rename atômico)
      6. força dirs 0700 e files 0600; valida _RESTORE_REPORT.json
      7. grava /tmp/omnimind/boot_restore.json (journal)
  → ./scripts/omnimind_vm_supervisor.sh start all
```

- Se algum serviço já estiver rodando com `--state-dir <run_root>`, o script
  recusa (exit 2) salvo `--force`: restaurar por baixo de um writer vivo é
  corrupção garantida.
- `--dry-run` verifica hashes e imprime o plano (`would_skip_live_data`,
  `would_replace_live_data`, `services_running`) sem escrever nada.
- `--print-systemd-unit` imprime a unit para a máquina real (ver §6); a unit
  não é instalada por este script. Para gerar com os paths da máquina real:
  `--run-root /var/lib/omnimind/run --print-systemd-unit`.
- Exit codes: 0 restaurado/skip/dry-run ok; 1 falha de restore/verificação;
  2 estado inseguro (serviço vivo, backup root ausente, args); 3 nenhum run
  válido.

O script escolhe o interpretador: `OMNIMIND_PYTHON`, senão `python3`, senão
`/usr/bin/python3` se for o único com `pyarrow` (para a checagem de Parquet).

## 6. VM × máquina real

| | VM (L4, container) | Máquina real (i5) |
|---|---|---|
| run root | `/tmp/omnimind/run` (volátil) | `/var/lib/omnimind/run` (persistente) |
| gerente | `scripts/omnimind_vm_supervisor.sh` / supervisord | systemd |
| backup | supervisor `--loop` (systemd timer não existe) | `deploy/systemd/omnimind-backup-supervisor.timer` |
| restore no boot | **obrigatório**: `omnimind_boot_restore.sh` antes do supervisor | opcional: `omnimind-boot-restore.service` (`--print-systemd-unit`) antes dos serviços |
| backup root | `/content/drive/MyDrive/omnimind_native_backups/runtime` | mesmo path (mount) ou root local sincronizado |
| perda de `/tmp` | restaura do GDrive e continua | não se aplica (disco persistente) |

Na VM o restore no boot é o mecanismo de continuidade: `/tmp` não sobrevive a
restart, então o estado psicanalítico vem do último run válido. Na máquina real
o disco é a verdade; o restore de boot existe para recuperação de desastre
(disco trocado/corrompido) e deve rodar **antes** das units dos serviços.

O GDrive é privado e o supervisor não escreve em repo público. O root do
runtime (`.../omnimind_native_backups/runtime`) é um subdiretório do root de
backup nativo para não disputar retenção com o supervisor legado de
relatórios/bancos (`.../omnimind_native_backups/<run_id>`); cada supervisor
poda apenas o próprio root.

## 7. Comandos

```bash
cd /content/omnimind-native

# 1) cobertura (não escreve nada)
python3 scripts/omnimind_backup_supervisor.py --dry-run \
  --config config/backup_supervisor.runtime.json

# 2) backup + upload verificado ao GDrive privado
python3 scripts/omnimind_backup_supervisor.py --once \
  --config config/backup_supervisor.runtime.json

# 3) inspecionar runs válidos (local + GDrive; profundidade 1)
python3 scripts/omnimind_backup_restore.py --list \
  --gdrive-root /content/drive/MyDrive/omnimind_native_backups/runtime

# 4) verificar um run sem escrever
python3 scripts/omnimind_backup_restore.py --latest --source gdrive --dry-run \
  --gdrive-root /content/drive/MyDrive/omnimind_native_backups/runtime

# 5) restaurar para um target novo (nunca sobrescreve)
python3 scripts/omnimind_backup_restore.py --latest --source gdrive \
  --gdrive-root /content/drive/MyDrive/omnimind_native_backups/runtime \
  --target /tmp/omnimind.restore-check

# 6) boot restore (VM): plano primeiro, depois real
./scripts/omnimind_boot_restore.sh --dry-run
./scripts/omnimind_boot_restore.sh
./scripts/omnimind_boot_restore.sh --replace   # quando há run root vivo
```

## 8. Evidência de 1 ciclo (2026-12-12, VM L4)

### 8.1 Dry-run (cobertura, nada escrito)

`python3 scripts/omnimind_backup_supervisor.py --dry-run --config
config/backup_supervisor.runtime.json` (o lake cresce entre o dry-run e o
backup; o run real ficou com 7.365 arquivos):

```
ok=True files=7355 restore_files=7303
runtime_integration_loop  files=3724 sqlite=2 parquet=3691  407.6 MB
runtime_kernel_core       files=8    sqlite=1 parquet=0     118.2 MB
runtime_mesh              files=3564 sqlite=1 parquet=3562    73.8 MB
runtime_workspace         files=7    sqlite=2 parquet=0      26.7 MB
```

### 8.2 Backup real + upload verificado

`--once --config config/backup_supervisor.runtime.json`, run
`20261212T153121Z-7aac1d43` (start 15:31:21Z, manifesto 15:35:32Z, upload
verificado ~15:37:28Z — ~6 min para 392 MiB):

```
{"ok": true, "run_id": "20261212T153121Z-7aac1d43", "status": "valid",
 "files": 7365, "restore_files": 7313, "bytes": 410803121,
 "remote": "20261212T153121Z-7aac1d43"}
counts: files=7365 bytes=410803121 restore_files=7313 errors=0 missing=7 warnings=[]
restore_roots: ['integration-loop','kernel-core','mesh','workspace']
actions: redacted_sqlite=7 redacted_parquet=7292 redacted_npz=52 redacted_text=8 copiados_limpos=6
sqlite:
  integration-loop/federation/dodecatiad_live.sqlite  81,604,608
  integration-loop/state.sqlite                       17,735,680
  kernel-core/state.sqlite                           103,886,848
  mesh/state.sqlite                                   20,086,784
  workspace/state.sqlite                              27,283,456
  workspace/phi_cache_runtime.sqlite                      40,960
  workspace/workspace/phi_cache_runtime.sqlite            16,384
parquet: 7292 parts
```

`missing=7` são as fontes legadas opcionais ausentes nesta VM (`erika_live`,
`audits`, `steer_state`, ...), registradas no manifesto — não são os DBs do
runtime. `_RESTORATION_POINT.json` = `valid` no local e no GDrive, com o mesmo
`manifest_sha256`.

### 8.3 Restore a partir do GDrive (target vazio) + verificação independente

```
python3 scripts/omnimind_backup_restore.py --latest --source gdrive \
  --gdrive-root /content/drive/MyDrive/omnimind_native_backups/runtime \
  --target /tmp/omnimind/restore-proof/run
→ ok=true layout=restore_path files=7365 bytes=410803121
  integrity: sqlite_checked=7 sqlite_ok=7 sqlite_rows=754831
             parquet_checked=7292 parquet_ok=7292 parquet_rows=7292 errors=[]
```

Verificação independente do relatório (não usa o código do restore):

```
# hashes.txt = "<sha256>  <restore_path>" para as 7365 entradas do manifesto
cd /tmp/omnimind/restore-proof/run && sha256sum -c hashes.txt --quiet
→ sha256sum_c_exit=0   (7365/7365 arquivos)
```

Histórico por DB restaurado (`immutable=1`, sem escrever):

| DB | tabela | linhas | ciclos |
|---|---|---:|---|
| integration-loop/state.sqlite | `loop_cycles` / `service_metrics` | 6112 | 1..2515 |
| integration-loop/state.sqlite | `engine_metrics` | 42784 | 1..2515 |
| integration-loop/federation/dodecatiad_live.sqlite | `dodecatiad_snapshots` | 6005 | 1..2515 |
| kernel-core/state.sqlite | `engine_metrics` / `engine_cycles` | 522696 / 2462 | 1..2462 |
| mesh/state.sqlite | `mesh_cycles` / `service_metrics` | 3791 / 121312 | 1..2438 |
| workspace/state.sqlite | `workspace_snapshots` | 3645 | 1..1941 |

`service_runs` preservado em todos: loop 5, kernel 5, mesh 2, workspace 12
(cada restart do supervisor no dia deixou uma linha).

### 8.4 Continuidade: serviço retoma do DB restaurado

`omnimind-mesh-service --ticks 1 --state-dir <restore>/mesh` sobre o DB
restaurado:

```
before: mesh_cycles=3791 service_runs=2 parquet_parts=3567
[startup] res_N2=0.000e0 res_RC=0.000e0 w_orth=4.663e-15
[cycle=1] status=operational parquet_ok=true
after:  mesh_cycles=3792 service_runs=3 parquet_parts=3568
```

O serviço abriu o DB restaurado, inseriu a própria linha em `service_runs`,
anexou um ciclo e uma part Parquet — não recriou o banco. (A contagem
`cycle=1` é o counter por processo do crate, ver §10.)

### 8.5 Boot restore a partir do GDrive real

```
./scripts/omnimind_boot_restore.sh --dry-run --run-root <sandbox>
  → run_id=20261212T153121Z-7aac1d43 files=7365 live_state_dirs=0
    would_skip_live_data=false

./scripts/omnimind_boot_restore.sh --run-root <sandbox>
  → status=restored sha256_verified=7365 sqlite_ok=7/7
    parquet_ok=7292/7292 source_manifest_sha256=<hash do run>
```

Journal em `boot_restore.json`; run root e subdirs 0700, files 0600.

### 8.6 Runs legados (sem `restore_path`) continuam restauráveis

O restore não quebra com runs anteriores a este P0:

```
python3 scripts/omnimind_backup_restore.py --run-id 20261210T190225Z-7df4a656 \
  --gdrive-root /content/drive/MyDrive/omnimind_native_backups \
  --target /tmp/omnimind/restore-proof/legacy
→ ok=true layout=legacy files=731 bytes=377914018
  integrity: sqlite_checked=4 sqlite_ok=4 sqlite_rows=6461 errors=[]
```

(o layout legado reconstrói `data/<spec>/<NNNNNN>_<nome>` sem prefixo `data/`,
como antes).

## 9. Retenção, tamanho e custo

- `retention_valid: 2` por root (local e remoto independentes). Runs
  `local_only`/`building`/inválidos não são contados nem apagados.
- Tamanho medido (run 20261212T153121Z-7aac1d43): **392 MiB / 7.365 arquivos**
  — kernel-core `state.sqlite` 104 MB, federação `dodecatiad_live.sqlite`
  82 MB, lake Parquet 7.292 parts / 111 MB (loop + mesh), loop `state.sqlite`
  18 MB, mesh `state.sqlite` 20 MB, workspace 27 MB, ativações NPZ 32 MB.
  O lake da federação cresce 1 part/ciclo (~1,5 KB/part comprimida neste
  estado), então o run cresce com o tempo de execução.
- Custo medido: ~4 min de processamento + ~2 min de upload/verificação ao
  GDrive = ~6 min por run nesta VM. Dominado por redação de SQLite
  (kernel-core ~83 MB ≈ 53 s medido) e re-escrita de 7.292 parts com `pyarrow`.
  Mantenha `interval_seconds: 1800`; não reduza sem medir.
- O backup é full (não incremental): o lake inteiro é re-escrito a cada run.
  Para lakes grandes, o próximo passo é sync incremental append-only; está
  fora do escopo deste P0 e documentado como limite (§10).

## 10. Limites conhecidos / o que este P0 não resolve

- **`cycles_total` é por processo**, não persistido: os serviços
  (`integration-loop`, `mesh`) reiniciam a contagem em 1 e gravam `cycle`
  duplicado no DB (histórico preservado em `service_runs`). Corrigir isso é
  código de crate, não de backup. O restore garante que o DB restaurado é
  aberto e **anexado** (nova linha por ciclo), não recriado.
- **`machine_id`**: o backup grava `/etc/machine-id` no manifesto. O restore
  recusa um run criado em outra máquina, a menos que `--allow-foreign-machine`
  seja usado explicitamente para migração. Runs antigos sem `machine_id` são
  aceitos como legado e reportam `machine_id=null`.
- **Redação muda valores**: colunas TEXT com path interno viram
  `<REDACTED:PATH>`. Schema, contagens e chaves numéricas são preservados; um
  valor textual que era path deixa de ser path. Para o runtime isso é
  aceitável (paths são recalculados no boot), mas não é cópia byte-a-byte do
  vivo — é cópia byte-a-byte do **snapshot redigido**, que é o que o manifesto
  atesta.
- **Parquet sem pyarrow**: default falha fechado; o opt-in copia sem redação de
  coluna e marca a entrada.
- **GDrive indisponível no boot**: sem run válido no root, o boot restore sai 3
  e o runtime sobe vazio (`/tmp` novo) — comportamento explícito, não silencioso.
- **Mount FUSE**: se o Drive não estiver montado no boot, o script falha em 2;
  a ordem de montagem é responsabilidade do operador (documentado em
  `docs/BACKUP_SUPERVISOR.md`).

## 11. Testes

Herméticos (`pytest`, sem tocar DB de produção):

```bash
python3 -m pytest -q tests/test_omnimind_backup_runtime_dbs.py \
  tests/test_omnimind_backup_supervisor.py tests/test_omnimind_backup_restore.py
```

`tests/test_omnimind_backup_runtime_dbs.py` cobre:

- DB SQLite **com WAL aberto** no momento do backup: as linhas do WAL entram no
  snapshot; `-wal`/`-shm` e logs não entram no manifesto.
- layout `data/<spec>/<árvore>` + `restore_path` por arquivo, incluindo
  `federation/.../dt=.../part-*.parquet` e `mesh/.../run=.../part-*.parquet`.
- restore reconstrói a árvore de runtime, SHA-256 confere 100%, sem arquivos
  extras, `integrity_check=ok`, contagem de linhas igual à origem, dirs 0700 e
  files 0600, sem `-wal`/`-shm` na árvore restaurada.
- `restore_path` inseguro (`../escape`) é rejeitado **antes** de escrever e o
  target não é criado.
- boot restore: dry-run sem escrita; restaura quando o run root está ausente;
  segundo boot com dado vivo → `skipped_live_data` sem alterar bytes;
  `--replace` move o run root para `.pre-restore-<ts>` e restaura.
- `pyarrow` ausente: falha fechada por default; opt-in copia e rotula.
- os dois configs versionados parseiam e cobrem os 4 run DBs obrigatórios.
