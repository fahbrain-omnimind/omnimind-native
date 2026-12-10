# MAPPING_35 — units com caminhos hardcoded

Data: 2026-12-10
Escopo: `/content/omnimind-kilombo-sovereign-live` (live, branch `sovereign`)
Origem do mapeamento: `docs/PORTING_MATRIX_2026-12-10.md` e `deploy/systemd/README.md` (nativo)
Gerador: `scripts/parameterize_systemd.py` (este repositório nativo)
Status: inventário + exemplo de parametrização. Nenhuma unit operacional live foi
reescrita, habilitada ou iniciada.

## 1. Achado principal

Existem **35 units `.service`** com os quatro marcadores simultâneos:

1. `/home/fahbrain`
2. `User=fahbrain` ou `Group=fahbrain`
3. `.venv`
4. `PYTHONPATH`

Distribuição:

| Diretório | Units |
|---|---:|
| `config/systemd` | 10 |
| `scripts/services` | 18 |
| `scripts/systemd` | 3 |
| `systemd/units` | 3 |
| `scripts/maintenance` | 1 |
| **Total** | **35** |

O 35º unit está em `scripts/maintenance/omnimind-collector-watchdog.service`,
fora dos quatro diretórios citados no contexto (`scripts/systemd`,
`scripts/services`, `systemd/units`, `config/systemd`). Esses quatro têm 34.

Outros fatos:

* Todos os 35 têm `User=fahbrain`; **22** também têm `Group=fahbrain` e **13** são
  user-only (sem `Group`). Nesse caso o systemd usa o grupo primário do usuário.
* Todos têm `WorkingDirectory=/home/fahbrain/projects/omnimind`.
* **4** units têm `ReadWritePaths` com caminhos hardcoded:
  `mind-monitor`, `omnimind-monitor`, `omnimind-backend`, `omnimind-federation`.
* **3** units usam wrapper `bash -c` no `ExecStart`:
  `mind-memory-monitor`, `omnimind-memory-monitor`, `omnimind-backend`.
* **1** unit tem múltiplos `ExecStart`: `omnimind-lalangue-daemon` (5 execuções
  sequenciais, `Type=oneshot`).
* **3** units já têm `EnvironmentFile` no source:
  `omnimind-litellm-proxy` (2 arquivos `.env*`), `omnimind-bio-15houses-refresh`
  (`.env`) e `omnimind-storage-watchdog` (`.env`).
* **1** unit usa `XDG_RUNTIME_DIR=/run/user/1000`
  (`omnimind-storage-mount-health-oracle`); o gerador troca por `/run/user/%U`.
* **1** unit usa `OMNIMIND_WRITABLE_DIRS` com `/home/fahbrain/omnimind_hot/data`
  (`omnimind-watchdog-supervisor`); o gerador troca por `%h/omnimind_hot/data`.
* **Não existe `/mnt/offload` nem `/content/hf_data` em nenhum `.service`/`.timer`
  do live** (grep retornou 0). Esses dois marcadores do contexto não aparecem nas
  units; provavelmente vêm de um layout/mount antigo. O mapeamento não os usa.
* `--all` no gerador encontra **47** units com os quatro marcadores em toda a
  árvore; as **12 extras** estão fora do escopo dos 35
  (`scripts/production/deploy` 3, `services/` 3, `src/services/` 1,
  `systemd/` raiz 5). Elas não foram mapeadas nem parametrizadas.

### Duplicatas/aliases

Três pares são alternativas com o mesmo comando/descrição. Instalar os dois pode
criar conflito; escolher a variante ativa antes de aplicar:

* `mind-core.service` ↔ `omnimind-core.service` (mesma descrição; ExecStart e
  dependencies diferentes: `src/daemon/omnimind_daemon.py` vs `-m src.main`;
  `mind.service` vs `omnimind.service`).
* `mind-memory-monitor.service` ↔ `omnimind-memory-monitor.service`
  (mesmo `ExecStart`/env; dependências de `mind.*` vs `omnimind.*`).
* `mind-monitor.service` ↔ `omnimind-monitor.service` (mesmo comando;
  `ReadWritePaths` e Documentation equivalentes).

## 2. Inventário por unit

`<proj>` = `/home/fahbrain/projects/omnimind`. A coluna `ExecStart` mostra a
entrada/source; units com wrapper ou múltiplas execuções estão nas notas.

| # | Arquivo (relativo ao live) | Type | User / Group | ExecStart (entrada) | PYTHONPATH | EnvironmentFile | Logs | Notas |
|---:|---|---|---|---|---|---|---|---|
| 1 | `config/systemd/mind-core.service` | simple | fahbrain / — | `<proj>/.venv/bin/python src/daemon/omnimind_daemon.py` | `<proj>` | — | `append: <proj>/logs/omnimind_core.log ; append: <proj>/logs/omnimind_core_error.log` | duplicate/alias de `omnimind-core` (mesma descrição; ExecStart/deps diferentes) |
| 2 | `config/systemd/mind-memory-monitor.service` | simple | fahbrain / fahbrain | `bash -c` (venv activate + python) | `<proj>` | — | journal | duplicate/alias de `omnimind-memory-monitor` (mesmo ExecStart/env) |
| 3 | `config/systemd/mind-monitor.service` | simple | fahbrain / fahbrain | `<proj>/.venv/bin/python scripts/monitoring/continuous_monitor.py` | `<proj>` | — | journal | `ReadWritePaths` logs/data; Documentation file URL; duplicate/alias |
| 4 | `config/systemd/mind-zombie.service` | simple | fahbrain / fahbrain | `<proj>/.venv/bin/python scripts/zombie_pulse.py` | `<proj>` | — | — |  |
| 5 | `config/systemd/omnimind-backend.service` | simple | fahbrain / fahbrain | `bash -c` (venv activate + python) | `<proj>:<proj>/src` | — | journal | pré-existente: `OnFailure` em `[Service]`; `DeviceAllow 'uvm rw'` inválido; não introduzido pelo gerador |
| 6 | `config/systemd/omnimind-bluetooth.service` | simple | fahbrain / fahbrain | `<proj>/.venv/bin/python3 scripts/mobile_distribution/omnimind_bluetooth_server.py` | `<proj>` | — | — |  |
| 7 | `config/systemd/omnimind-core.service` | simple | fahbrain / — | `<proj>/.venv/bin/python -m src.main` | `<proj>:${PYTHONPATH}` | — | `append: <proj>/logs/omnimind_core.log ; append: <proj>/logs/omnimind_core_error.log` | pré-existente: `PYTHONPATH=...:${PYTHONPATH}` não é expandido pelo systemd em `Environment=` |
| 8 | `config/systemd/omnimind-erika-kernel.service` | simple | fahbrain / fahbrain | `<proj>/.venv/bin/python <proj>/src/erika/kernel_daemon_v1.py` | `<proj>/src` | — | — | fonte tinha valor de Environment com espaços sem aspas; gerador quoted e verify ficou limpo |
| 9 | `config/systemd/omnimind-memory-monitor.service` | simple | fahbrain / fahbrain | `bash -c` (venv activate + python) | `<proj>` | — | journal | duplicate/alias de `mind-memory-monitor` |
| 10 | `config/systemd/omnimind-monitor.service` | simple | fahbrain / fahbrain | `<proj>/.venv/bin/python scripts/monitoring/continuous_monitor.py` | `<proj>` | — | journal | `ReadWritePaths` logs/data; Documentation file URL; duplicate/alias |
| 11 | `scripts/maintenance/omnimind-collector-watchdog.service` | oneshot | fahbrain / — | `<proj>/.venv/bin/python <proj>/scripts/maintenance/omnimind_collector_watchdog.py` | `<proj>` | — | — | o 35º unit, fora dos quatro diretórios citados; user-only |
| 12 | `scripts/services/omnimind-codex-sovereign-maintenance.service` | oneshot | fahbrain / — | `<proj>/.venv/bin/python <proj>/scripts/maintenance/run_codex_sovereign_maintenance.py` | `<proj>` | — | — | user-only |
| 13 | `scripts/services/omnimind-decentralized-failure-ledger.service` | oneshot | fahbrain / fahbrain | `<proj>/.venv/bin/python <proj>/scripts/analysis/decentralized_failure_ledger_collector.py` | `<proj>` | — | journal |  |
| 14 | `scripts/services/omnimind-disk-guardian.service` | oneshot | fahbrain / fahbrain | `<proj>/.venv/bin/python <proj>/scripts/maintenance/storage_watchdog.py` | `<proj>` | — | — |  |
| 15 | `scripts/services/omnimind-federation.service` | simple | fahbrain / fahbrain | `<proj>/.venv/bin/python scripts/services/omnimind_federation_daemon.py` | `<proj>` | — | journal | 4 `ReadWritePaths` (inclui `/var/log`) |
| 16 | `scripts/services/omnimind-fractal-microscope.service` | oneshot | fahbrain / fahbrain | `<proj>/.venv/bin/python <proj>/scripts/analysis/run_fractal_microscope_internal.py` | `<proj>` | — | — |  |
| 17 | `scripts/services/omnimind-journal-archive-compress.service` | oneshot | fahbrain / — | `<proj>/.venv/bin/python <proj>/scripts/maintenance/journal_archive_compress.py --days-old 1 --upload pcloud` | `<proj>` | — | — | user-only |
| 18 | `scripts/services/omnimind-lexeme-federation-distribution.service` | simple | fahbrain / — | `<proj>/.venv/bin/python <proj>/scripts/services/omnimind_lexeme_federation_daemon.py --interval-sec 30` | `<proj>` | — | `append: <proj>/logs/lexeme_federation_distribution.log` | user-only |
| 19 | `scripts/services/omnimind-litellm-proxy.service` | simple | fahbrain / fahbrain | `<proj>/.venv/bin/litellm --config <proj>/litellm_fixed_new.yaml --port 4000 --host 127.0.0.1` | `<proj>` | `.env.litellm ; .env.gitlab` | — | `EnvironmentFile` x2; Documentation file URL; entrypoint litellm |
| 20 | `scripts/services/omnimind-mcp-health-4360.service` | simple | fahbrain / fahbrain | `<proj>/.venv/bin/python3 <proj>/src/integrations/mcp_health_check_4360.py` | `<proj>` | — | journal |  |
| 21 | `scripts/services/omnimind-physics-local-ci.service` | oneshot | fahbrain / — | `<proj>/.venv/bin/python <proj>/scripts/maintenance/omnimind_local_ci_audit.py` | `<proj>` | — | — | user-only |
| 22 | `scripts/services/omnimind-qdrant-sqlite-sync.service` | oneshot | fahbrain / — | `<proj>/.venv/bin/python <proj>/scripts/runtime/qdrant_sqlite_sync.py --batch-size 200` | `<proj>` | — | — | user-only |
| 23 | `scripts/services/omnimind-quantum-lexicon-watchdog.service` | oneshot | fahbrain / fahbrain | `<proj>/.venv/bin/python <proj>/scripts/maintenance/quantum_lexicon_watchdog.py --mode systemd` | `<proj>` | — | — |  |
| 24 | `scripts/services/omnimind-reports-runtime-aegis-cycle.service` | oneshot | fahbrain / — | `<proj>/.venv/bin/python3 <proj>/scripts/analysis/run_reports_runtime_aegis_cycle.py` | `<proj>` | — | — | user-only |
| 25 | `scripts/services/omnimind-reports-runtime-zenodo-operational-watch.service` | oneshot | fahbrain / — | `<proj>/.venv/bin/python3 <proj>/scripts/analysis/build_reports_runtime_zenodo_operational_watch.py` | `<proj>` | — | — | user-only |
| 26 | `scripts/services/omnimind-storage-mount-health-oracle.service` | oneshot | fahbrain / fahbrain | `<proj>/.venv/bin/python <proj>/scripts/system/omnimind_storage_mount_health_oracle.py` | `<proj>` | — | `append: <proj>/logs_local/storage_mount_health_oracle.log` | `XDG_RUNTIME_DIR=/run/user/1000 -> /run/user/%U` |
| 27 | `scripts/services/omnimind-storage-movement-import.service` | oneshot | fahbrain / fahbrain | `<proj>/.venv/bin/python <proj>/scripts/system/omnimind_storage_movement_history.py import-events --start-recent-fallback 1` | `<proj>` | — | `append: <proj>/logs_local/storage_movement_import.log` |  |
| 28 | `scripts/services/omnimind-watchdog-supervisor.service` | oneshot | fahbrain / — | `<proj>/.venv/bin/python <proj>/scripts/maintenance/watchdog_supervisor.py` | `<proj>` | — | `append: <proj>/logs_local/watchdog_supervisor_unit.log` | `OMNIMIND_WRITABLE_DIRS` tem `/home/fahbrain/omnimind_hot/data -> %h/omnimind_hot/data` |
| 29 | `scripts/services/omnimind-zenodo-closure-continuity-watch.service` | oneshot | fahbrain / fahbrain | `<proj>/.venv/bin/python <proj>/scripts/analysis/zenodo_closure_continuity_watch.py` | `<proj>` | — | — | `ExecStartPre` + `ExecStart` |
| 30 | `scripts/systemd/omnimind-bio-15houses-refresh.service` | oneshot | fahbrain / — | `<proj>/.venv/bin/python <proj>/scripts/maintenance/bio_15houses_refresh_incremental.py` | `<proj>` | `.env` | journal | `EnvironmentFile .env` |
| 31 | `scripts/systemd/omnimind-sovereign-cmd-executor.service` | simple | fahbrain / fahbrain | `<proj>/.venv/bin/python -m src.infrastructure.sovereign_command_executor` | `<proj>` | — | `append: <proj>/logs_local/sovereign_cmd_executor.log` |  |
| 32 | `scripts/systemd/omnimind-storage-watchdog.service` | simple | fahbrain / — | `<proj>/.venv/bin/python <proj>/scripts/maintenance/storage_watchdog.py` | `<proj>` | `.env` | journal | `EnvironmentFile .env` |
| 33 | `systemd/units/omnimind-devbrain-recovery-daemon.service` | simple | fahbrain / fahbrain | `<proj>/.venv/bin/python <proj>/scripts/system/devbrain_recovery_daemon.py` | `<proj>` | — | `append: <proj>/logs_local/devbrain_recovery_daemon.log` |  |
| 34 | `systemd/units/omnimind-devbrain-recursive-indexer.service` | oneshot | fahbrain / fahbrain | `<proj>/.venv/bin/python <proj>/scripts/system/devbrain_recursive_indexer.py --recent-days 90 --time-budget-sec 420 --layer-cap 400 --broad-cap 900` | `<proj>` | — | `append: <proj>/logs_local/devbrain_recursive_indexer.log` |  |
| 35 | `systemd/units/omnimind-lalangue-daemon.service` | oneshot | fahbrain / fahbrain | 5x `ExecStart` (sequenciais) | `<proj>` | — | `append: <proj>/logs_local/lalangue_daemon.log` | 5 `ExecStart` sequenciais; Documentation x2; logs_local |

## 3. Regras de parametrização

O gerador (`scripts/parameterize_systemd.py`) transforma cada unit numa cópia
parametrizada. Regras aplicadas:

| Campo / padrão | Substituição | Observação |
|---|---|---|
| `User=fahbrain` | `User=%u` | `%u` resolve para `fahbrain`; `Group=fahbrain` também `%u` |
| `Group=fahbrain` | `Group=%u` | units user-only não ganham `Group` (systemd usa o grupo primário) |
| `/home/fahbrain/projects/omnimind` em `WorkingDirectory`, `ReadWritePaths*`, `StandardOutput/StandardError`, `Documentation`, `EnvironmentFile` | `%h/projects/omnimind` | `%h` é o home do `User=%u` |
| `/home/fahbrain/projects/omnimind` em `ExecStart*` | `${OMNIMIND_ROOT}/...` | `ExecStart` expande variáveis de ambiente |
| `/home/fahbrain/projects/omnimind/.venv/bin/...` em `ExecStart*` | `${OMNIMIND_VENV}/bin/...` | ver aviso do primeiro argumento abaixo |
| `/home/fahbrain/projects/omnimind/.venv/bin/...` em `Environment=VIRTUAL_ENV/PATH` | `%h/projects/omnimind/.venv/...` | `Environment=` não expande variáveis; usa specifier |
| `Environment=PROJECT_ROOT=...`, `OMNIMIND_WORKSPACE=...`, `OMNIMIND_PROJECT_ROOT=...`, `OMNIMIND_ROOT=...` | `%h/projects/omnimind` | aliases do root |
| `Environment=PYTHONPATH=...` | `%h/projects/omnimind[...]` | preserva `/src` e o sufixo `${PYTHONPATH}` original |
| `Environment=PATH=/home/.../.venv/bin:...` | `%h/projects/omnimind/.venv/bin:...` | só o primeiro componente muda |
| `Environment=XDG_RUNTIME_DIR=/run/user/1000` | `/run/user/%U` | `%U` é o UID do `User=%u` (1000 no fahbrain) |
| `/home/fahbrain/omnimind_hot/data` | `%h/omnimind_hot/data` | usado em `OMNIMIND_WRITABLE_DIRS` |
| `Environment=OMNIMIND_ROOT/VENV/LOGS` (bloco inserido) | `%h/projects/omnimind`, `%h/projects/omnimind/.venv`, `%h/projects/omnimind/logs` | definem as variáveis para o processo |
| `EnvironmentFile=-%h/projects/omnimind/omnimind.env` (bloco inserido) | opcional (`-` se não existir) | sobreposições opcionais; source já com `EnvironmentFile` mantém os caminhos parametrizados |

### Dois detalhes importantes do systemd

1. **O primeiro argumento de `ExecStart` não pode ser uma variável.**
   `ExecStart=${OMNIMIND_VENV}/bin/python ...` é rejeitado por
   `systemd-analyze verify` (“Neither a valid executable name nor an absolute
   path”). Por isso o gerador usa:
   `/usr/bin/env ${OMNIMIND_VENV}/bin/python ...`.
   O `/usr/bin/env` é o executável absoluto; o interpretador venv continua
   parametrizado. O mesmo padrão é aplicado a `ExecStartPre`/`ExecStartPost`
   quando começam com o venv.
2. **`Environment=` não expande variáveis.** O valor é literal (só specifiers
   `%h`/`%u`/`%U` são expandidos). Por isso `Environment=OMNIMIND_ROOT=...`
   usa `%h`, e `ExecStart` usa `${OMNIMIND_ROOT}`. A linha
   `Environment=PYTHONPATH=...:${PYTHONPATH}` do `omnimind-core` é um problema
   pré-existente: o systemd não expande `${PYTHONPATH}` ali; o gerador sinaliza
   e preserva o texto.

### Bloco inserido no `[Service]` (antes de `[Install]`)

```ini
Environment=OMNIMIND_ROOT=%h/projects/omnimind
Environment=OMNIMIND_VENV=%h/projects/omnimind/.venv
Environment=OMNIMIND_LOGS=%h/projects/omnimind/logs
EnvironmentFile=-%h/projects/omnimind/omnimind.env
```

O `EnvironmentFile` é opcional (`-`): se o arquivo não existir, nada é lido e não
há erro. Ele serve para overrides por deployment; paths continuam sendo
parametrização da unit, não literais no arquivo.

### Exemplo: `config/systemd/mind-core.service`

Source (trecho):

```ini
User=fahbrain
WorkingDirectory=/home/fahbrain/projects/omnimind
ExecStart=/home/fahbrain/projects/omnimind/.venv/bin/python src/daemon/omnimind_daemon.py
Environment=PYTHONPATH=/home/fahbrain/projects/omnimind
StandardOutput=append:/home/fahbrain/projects/omnimind/logs/omnimind_core.log
```

Gerado:

```ini
User=%u
WorkingDirectory=%h/projects/omnimind
ExecStart=/usr/bin/env ${OMNIMIND_VENV}/bin/python src/daemon/omnimind_daemon.py
Environment=PYTHONPATH=%h/projects/omnimind
StandardOutput=append:%h/projects/omnimind/logs/omnimind_core.log
...
Environment=OMNIMIND_ROOT=%h/projects/omnimind
Environment=OMNIMIND_VENV=%h/projects/omnimind/.venv
Environment=OMNIMIND_LOGS=%h/projects/omnimind/logs
EnvironmentFile=-%h/projects/omnimind/omnimind.env
```

O `ExecStart` usa caminho relativo `src/daemon/...` porque o
`WorkingDirectory=%h/projects/omnimind` define o diretório de trabalho; o
interpretador é o venv parametrizado.

## 4. Exceções e unidades críticas

* **3 wrappers `bash -c`** (`mind-memory-monitor`,
  `omnimind-memory-monitor`, `omnimind-backend`): o gerador reescreve
  `source .../activate && cd ... && python[3] ...` para
  `/usr/bin/env ${OMNIMIND_VENV}/bin/python[3] ${OMNIMIND_ROOT}/...`,
  removendo o shell e a ambiguidade de expansão. O `ExecStartPre` do backend
  (`pkill -f "python3 src/main.py"`) e o `ExecStartPost` (curl/health) ficam
  como `/bin/bash -c` absolutos, sem caminho hardcode.
* **`omnimind-lalangue-daemon`**: 5 `ExecStart` sequenciais (weaver, scanner,
  network scanner, materialize SQL, lexeme eBPF). O gerador preserva as 5
  entradas e parametriza cada uma; `Type=oneshot` e
  `TimeoutStartSec=600` permanecem.
* **`omnimind-zenodo-closure-continuity-watch`**: `ExecStartPre` roda
  `build_campaign_scientific_coverage_audit.py` antes do `ExecStart`; ambos
  parametrizados.
* **`omnimind-backend`**: tem dois erros de sintaxe **pré-existentes** no source:
  `OnFailure=` em `[Service]` (deveria ser `[Unit]`) e
  `DeviceAllow=char-nvidia-uvm-tools rw` (direitos de dispositivo inválidos).
  O gerador não os corrige porque exigiriam decisão de configuração, não
  parametrização. `systemd-analyze verify` mostra os mesmos 2 erros no source e
  no generated; não há erro novo.
* **`omnimind-erika-kernel`**: o source tem
  `Environment=ERIKA_TRIGGER_KEYWORDS=... no space ...` sem aspas; o systemd
  ignora o tail e emite “Invalid environment assignment”. O gerador coloca o
  valor entre aspas preservando o conteúdo; o generated verifica limpo. É uma
  correção de sintaxe aplicada só na cópia parametrizada.
* **`omnimind-core`**: `PYTHONPATH=...:${PYTHONPATH}` não é expandido pelo
  systemd em `Environment=`; o gerador mantém e sinaliza. Se a intenção era
  acumular o `PYTHONPATH` herdado, o correto é resolver isso em
  `EnvironmentFile`/script, não em `Environment=`.
* **Duplicatas/aliases**: ver seção 1. O gerador processa os 35, mas a aplicação
  deve escolher uma variante por par para não subir dois núcleos/monitores.
* **O 35º unit** (`scripts/maintenance/omnimind-collector-watchdog.service`) não
  está nos quatro diretórios citados; está incluído para fechar a contagem de 35.
* **`/mnt/offload` e `/content/hf_data`**: ausentes em todas as units. Se um
  deployment futuro usar esses mounts, eles devem entrar como `EnvironmentFile`/
  caminhos explícitos, não como pretensão deste mapeamento.

## 5. Verificação

Comandos executados (nativo):

```bash
python3 -m py_compile scripts/parameterize_systemd.py
python3 scripts/parameterize_systemd.py --check
python3 scripts/parameterize_systemd.py \
    --output-dir /root/.hermes/cache/scratch/param-final --verify
```

Resultado:

* `--check`: **35 units** correspondem aos quatro marcadores (escopo de 35;
  `--all` mostra 47 no tree inteiro).
* Geração: **35/35** units copiadas para o diretório de saída, com `manifest.csv`.
* Nenhum `/home/fahbrain`, `/home/fahbrain/projects/omnimind` ou `.venv/bin/`
  literal restante nas 35 saídas (verificado no manifest: contagens 0).
* `systemd-analyze verify` por unit, comparando erros de sintaxe com o source:
  * **34 units**: sem erro novo.
  * **`omnimind-backend`**: 2 erros pré-existentes idênticos ao source
    (`OnFailure` em `[Service]`, `DeviceAllow 'uvm rw'`); não introduzidos.
  * **`omnimind-erika-kernel`**: o source tinha 1 erro de environment value sem
    aspas; o gerador quoted e a saída verifica limpo (erro corrigido na cópia).
* Três units geradas mostram aviso ambiental de dependência ausente no container
  (`mind.service`, `omnimind.service`, `omnimind-mcp.service`), não erro de
  sintaxe: o container não tem as units operacionais live instaladas.
* `bash -n`/`make -n` não se aplicam: não houve mudança de script shell ou
  Makefile; o entregável é Python + units. O gerador passou em `py_compile` e
  `--check`.

## 6. Não alterado / próximo incremento

* Nenhuma unit live foi reescrita, movida, habilitada ou iniciada.
* Nenhum commit/push foi feito.
* O gerador só escreve em `--output-dir` e nunca no source. Para aplicar:
  1. gerar para um diretório de staging;
  2. revisar diff por unit (especially wrappers, múltiplos `ExecStart`, duplicatas);
  3. escolher uma variante por par de aliases;
  4. instalar em staging/directory de unidades, `systemd-analyze verify` e só
     então `systemctl daemon-reload`/enable, com janela de rollback;
  5. manter os source live até validação.
* O gerador é um exemplo/first cut para os 35; units exóticas podem precisar de
  override manual. `--all` mostra 47 matches, mas as 12 extras fora do escopo
  não estão mapeadas neste documento.