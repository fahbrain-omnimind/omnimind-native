# Auditoria de onboarding — OmniMind Native do zero

- Data: 2026-12-23
- Autor: Hermes (auditoria de documentação/onboarding)
- Escopo: leitura de `COMECE_AQUI.md`, `README.md`, `DEPLOYMENT.md`, `AGENTS.md`,
  `.mcp.json`, `scripts/start_standalone_stack.sh`, `scripts/omnimind_python_env.sh`,
  `scripts/omnimind_boot_restore.sh`, `scripts/omnimind_hf_backup.py`,
  `patches/llama_cb_eval.patch`, `/content/omnimind_env.sh`, mais os arquivos que
  explicações desses documentos dependem (`scripts/omnimind_install.sh`,
  `scripts/omnimind_systemd_units.py`, `scripts/omnimind_runtime_doctor.py`,
  `scripts/omnimind_backup_restore.py`, `config/backup_supervisor.example.json`,
  `requirements-iit4.txt`, `requirements-quantum.txt`, `.github/workflows/ci.yml`,
  `docs/design/BACKUP_RUNTIME_DBS.md`, `docs/design/BACKUP_SUPERVISOR.md`,
  `docs/design/SUPERVISOR_DUAL_MODE.md`, `deploy/systemd/`).
- Commit de referência: `91724ac78d1f` (HEAD), árvore de trabalho com 7 arquivos
  modificados e 6 não rastreados (incl. este relatório). As verificações abaixo
  foram feitas na árvore de trabalho, não em um clone limpo. Dois arquivos
  mudaram durante a auditoria (`scripts/omnimind_hf_backup.py` em 13:23 e
  `patches/llama_cb_eval.patch` modificado); o relatório reflete o estado em
  13:40, não a versão inicial lida no início.

---

## 0. O que foi executado vs. o que foi só lido

Esta seção separa observação direta de inferência, conforme a constituição do
repo. Nada abaixo é estimativa apresentada como medição.

### 0.1 Caminho do novato — resumo (mapeamento F1–F18)

1. **Rust + `cargo test` + build**: o comando do CI
   (`cargo test --workspace --exclude omnimind-py`) funciona (exit 0), mas as docs
   não o ensinam; `cargo test` cru falha no link (exit 101); o build gera 16 bins,
   o launcher espera 14 (F11/F13).
2. **Venvs Python**: o script fixa 3.12, mas os venvs testados são 3.13.18;
   `pyphi` é um venv separado sem pyarrow/hub; o bindings PyO3 precisa
   `--interpreter` e `uv pip` (não `pip`, que não existe no venv) (F12/F13).
3. **Variáveis de ambiente**: o launcher não fonta `/content/omnimind_env.sh`; o
   processo em execução tem as vars, mas um start novo perde MPS/steer/coupling;
   há três caminhos default de `mps.bin` (F9).
4. **llama.cpp + patch**: o patch commitado não tem `nemotron_h_block_out-` e o de
   trabalho está corrompido em linha 147; o build script default 89 e não checa
   hook/smoke (F10/F11).
5. **Restore + saúde**: o script HF não está no clone; o restore atual tem guards
   mas apaga o pré-restore, sem `machine_id`/`_RESTORE_REPORT`; o backup existente
   é `include_parquet=false`; o doctor default é falso negativo e não cobre o
   gemelo/explica o shadow (F5/F6/F7/F15). O doctor também é dependente de
   janela: `--interval 1` deu shadow degraded/exit 2; `--interval 0` deu
   workspace failed/exit 1.

| Verificação | Como foi feita | Resultado observado |
|---|---|---|
| `scripts/omnimind_hf_backup.py` está versionado? | `git ls-files`, `git log --` | Não está em git (`git log` vazio; `git status` mostra `??`). Só é referenciado em `AGENTS.md`, também não rastreado. |
| `.mcp.json` e `AGENTS.md` estão versionados? | `git ls-files --error-unmatch` | Não (os três aparecem como `??`). Um clone novo não tem nenhum dos dois. |
| Patch do llama.cpp cobre `nemotron_h_block_out-`? | `grep -n nemotron patches/llama_cb_eval.patch`; `git show HEAD:patches/llama_cb_eval.patch` | O patch **commitado** não tem (0 ocorrências, só `l_out-`). A árvore de trabalho adicionou o hook Nemotron, mas o arquivo está **corrompido** em `@@ -1769,6 +1888,17 @@` (linha 147): `git apply --check` retorna `corrupt patch at line 147`. O `git diff` completo (repo + Nemotron) aplica limpo em `main 7013832`. |
| O patch aplica num llama.cpp atual? | worktree limpo em `HEAD` + `git apply --check` | Patch commitado: aplica (`COMMITTED_APPLIES`), mas sem Nemotron. Patch de trabalho: falha por corrupção. `git diff` completo (com Nemotron): aplica (`COMBINED_APPLIES`). O build em `/content/llama.cpp` só funcionou porque as duas alterações foram aplicadas manualmente e o binário foi recompilado. |
| `cargo test --workspace --exclude omnimind-py` é o comando do CI? | `.github/workflows/ci.yml:53` | Sim, é exatamente o comando do CI. Não consta em `COMECE_AQUI.md`/`DEPLOYMENT.md`. |
| `cargo test --workspace --exclude omnimind-py` passa? | executado com cargo 1.100.1 / rustc 1.100.1 | **Exit 0**; todos os alvos `test result: ok` (alguns crates com 0 testes). |
| `cargo test --workspace` (inclui omnimind-py) falha? | executado | **Exit 101** no link: `undefined symbol: PyErr_WriteUnraisable`, `Py_IsFinalizing` etc. — a armadilha do `extension-module` é real. |
| `cargo build --release` gera os bins? | executado | **Exit 0**; 16 bins `omnimind-*-service` (incl. `kernel-engines-service`) + `omnimind-gemelo-daemon` + `libomnimind_native.so`. O launcher espera 14 dos 16. |
| Venvs reais | `/content/venvs/omnimind/bin/python -V`, `pyphi/bin/python -V`, imports | omnimind: 3.13.18, tem pyarrow/huggingface_hub/duckdb/fastapi. pyphi: 3.13.18, tem pyphi 2.0.0rc5.dev74, **não** tem pyarrow/huggingface_hub/duckdb. |
| `scripts/omnimind_python_env.sh` funciona? | `which uv`, leitura do script | `uv` existe (0.13.17); `/usr/bin/python3.12` existe (3.12.3). O script fixa 3.12 e cria um venv 3.12, enquanto os venvs atuais são 3.13.18; não executado (recriaria o venv). |
| Caminho de restore do HF | `--list` (read-only) e download do manifesto | Repo privado tem 2 backups (~1.24 GB cada). Mais novo: `include_parquet=False`, 426 arquivos, 24 SQLite com integridade `ok`, `git_head=91724ac78d1f`, tar 1.244.464.709 bytes, SHA-256 `f36f2186…e61`. |
| Restore do HF end-to-end | tentado com `--force` para `/tmp/omnimind/hf-restore-test` | **Não concluído**: baixou/extraiu o tar (~1,2 GB), passou pela checagem de integridade e chegou a ~1,1 GB em staging; o processo foi morto em 560 s durante a cópia final. Confirma que o caminho funciona até a cópia, mas o restore completo de um tar com `mesh/state.sqlite` de 1,7 GB leva >9 min aqui e precisa de disco/tempo. |
| Doctor com run root correto | `omnimind_runtime_doctor.py --run-root data/run --interval 1` | 13 `operational`, `shadow` `degraded` (motivo: primário ausente, observador de fallback), 1 WARN legado em `mesh_cycles.loss_max`; overall `degraded`, exit 2. Com `--interval 0`: 13 `operational` + 1 `failed` (workspace: cycles 761→761, DB growth 0, `frame_cycle DB=761 != frame=762`), `shadow` operational, overall `failed`, exit 1 — resultado dependente da janela de probe. |
| Doctor sem `OMNIMIND_RUN_ROOT` | mesmo comando sem `--run-root` (default `$TMPDIR/omnimind/run`) | Todos os 14 `absent`, overall `degraded`, exit 2 — falso negativo (os serviços estavam rodando em `data/run`). |
| Env do servidor Erika em execução | `/proc/<pid>/environ` (nomes apenas) | O uvicorn **tem** `OMNI_SERVER_MPS_BIN`, `OMNI_SERVER_STEER_BIN`, `OMNIMIND_COUPLE_SPIKING_BOUNDED`, `OMNIMIND_RUN_ROOT`, `HF_TOKEN` (foi iniciado com o env). O launcher `start_standalone_stack.sh`, porém, não fonta `/content/omnimind_env.sh`, então um start novo pelo launcher não herdaria essas vars. |
| Gemelo observer | `/tmp/omnimind/logs/gemelo.log` e `runtime_config/kernel_ternary/` | Log mostra falhas históricas `write .../kernel_ternary/ternary: No such file or directory` (ciclos ~81–127). O diretório existe agora (criado em 13:23, com `ternary`), mas o launcher não o cria. |
| Shadow em observer fallback | `data/run/shadow/metrics.json` + `state.sqlite` (read-only) | `mode=observer_only`, `status=degraded`, `cycles_ok=0`, `cycles_failed=798`, `shadow_ticks` 23.804; `domain.degraded_reasons`: "primário ausente (... observador de fallback — estado principal não materializado". Últimos ticks todos `degraded`. |
| `/proc/omnimind` | `ls /proc/omnimind` | Não existe; o doctor reporta `vm_proc: true`, `mode: vm_native_proc` (não é degradação). |
| `config/backup_supervisor.runtime.json` | `ls config/` | Não existe; só `config/backup_supervisor.example.json`, com caminhos `/tmp/omnimind/run` e GDrive placeholder. |
| `/content/load_secrets.sh` permissões | `ls -l` | `-rw-------` (0600) neste momento; conteúdo não lido/impresso. A observação 0644 do rascunho anterior estava desatualizada. |

---

## 1. Veredito

Um novato consegue **clonar, instalar Rust e compilar** (verificado: `cargo test
--workspace --exclude omnimind-py` exit 0; `cargo build --release` exit 0 com
16 bins + `omnimind-gemelo-daemon`), mas não consegue seguir só os documentos de
"zero a operacional" até: (a) ter os 14 bins certos, (b) criar os dois venvs no
layout testado, (c) fazer o restore dos bancos canônicos incl. `mesh/state.sqlite`
e os lags Parquet, (d) saber que `shadow` em observer fallback é esperado, e
(e) validar a saúde sem falso negativo/verdadeiro positivo. Os principais
bloqueios são: ferramentas não versionadas (`omnimind_hf_backup.py`, `.mcp.json`),
um patch de llama.cpp **corrompido na árvore de trabalho e sem Nemotron no
commit**, raízes de run root divergentes, restore HF que apaga o pré-restore e
não tem `machine_id`/`_RESTORE_REPORT`, e doctor com default errado.

Severidade agregada: 3 críticos, 7 altos, 5 médios, 3 baixos (ver F1–F18).

### Tabela-resumo

| ID | Achado | Sev. | Bloqueia o quê |
|---|---|---|---|
| F1 | `omnimind_hf_backup.py` não está em git; clone novo não tem backup/restore HF | Crítico | Restore canônico por HF |
| F2 | `omnimind_install.sh` (instalador real) não é documentado; docs apontam binários/caminhos inexistentes | Crítico | Caminho zero→operacional |
| F3 | Quatro raízes de run distintas (`data/run`, `/tmp/omnimind/run`, `~/.local/share/omnimind/run`, config do backup) | Alto | Restore não é usado pelos serviços |
| F4 | Sem nenhum passo de `HF_TOKEN`/repo privado/escopo; permissão do secret não é verificada | Alto | Backup/restore HF falham ou vazam |
| F5 | Backup HF hoje default `include_parquet=True`, mas os 2 backups existentes foram feitos com `false`; o restore não confere parquet | Alto | Restore dos backups atuais perde lake 464D |
| F6 | Restore HF atual tem guarda/dry-run/integridade, mas apaga o `.pre-restore-*` que cria, não tem `machine_id`/`_RESTORE_REPORT`, e `--force` ignora serviços | Alto | Perda/limitação do estado anterior; restore lento |
| F7 | Boot restore é só GDrive/local, root default diferente e depende de config inexistente | Alto | Restore no boot não é turnkey |
| F8 | `start_standalone_stack.sh` ignora bins ausentes, não cria `runtime_config/kernel_ternary`, não checa saúde | Alto | Daemons "subidos" que falham em ticks |
| F9 | Launcher não propaga `/content/omnimind_env.sh` (o processo em execução tem as vars, mas um start novo pelo launcher não); 3 caminhos default de mps.bin | Alto | T0 gate/steering/coupling silenciosamente off em start novo |
| F10 | Patch commitado sem `nemotron_h_block_out-` e versão de trabalho **corrompida** em linha 147 (`git apply` falha) | Crítico | Build do llama.cpp e captura Nemotron |
| F11 | Build llama.cpp: CUDA arch 89 hardcoded, sem toolkit/detecção/verificação; dirty tree pula patch em silêncio | Médio | Build falha ou server sem cb_eval |
| F12 | Docs de venv contraditórias (3.12/quantum3/requirements-quantum vs 3.13/pyphi/requirements-iit4); `python_env.sh` fixa 3.12 e exige `uv` não documentado | Médio | Venv errado/incompleto |
| F13 | `COMECE_AQUI` §3 lista 7 crates/status 2026-12-08; não documenta o comando de CI (que passa) nem o `cargo test` cru que falha no link; falta pacotes do CI, cmake/ninja, nvcc, python3-dev, uv, tempo/disco | Médio | Testes/build falham por falta de pacote |
| F14 | `DEPLOYMENT.md` Mode 1/2 referencia `omnimind-sovereign-daemon` e `/content/omnimind-kilombo-sovereign` (inexistentes); units manuais ≠ `deploy/systemd` (5) vs installer (14 geradas) | Médio | Instalação real falha/ortodoxia confusa |
| F15 | Doctor default run root `$TMPDIR/omnimind/run` (falso "absent"); não inclui `gemelo-daemon`; `shadow degraded` não explica fallback; overall fica `degraded` | Médio | Diagnóstico enganoso |
| F16 | `.mcp.json`/AGENTS.md não versionados, caminhos `/content` hardcoded, sem HF_TOKEN, sem instrução de cliente | Baixo | MCP não sobe em clone novo |
| F17 | Sem troubleshooting para os problemas reais (cargo no PATH, uv, nvcc, patch/corruptura, 401 HF, GDrive, port 8081, bins ausentes, /proc ausente, restore lento) | Baixo | Tempo de depuração |
| F18 | Claims de status ("7 crates passam", "18 passed pytest", "14/14 operacionais") são snapshots sem commit/data, alguns já desatualizados | Baixo | Confiança errada do novato |

---

## 2. Detalhamento por bloco

### F1 — O script de backup/restore HF não existe no clone (Crítico)

Evidência:

- `git ls-files scripts/omnimind_hf_backup.py` → vazio.
- `git log --oneline -- scripts/omnimind_hf_backup.py` → vazio.
- `git status --short` → `?? scripts/omnimind_hf_backup.py`.
- Única menção: `AGENTS.md:51` (arquivo também `??`).
- `grep -rln omnimind_hf_backup` no repo → só `AGENTS.md`.

Impacto: o método de restore canônico por HF pedido na auditoria simplesmente não
está disponível para quem clona o repositório. Quem só tem o clone não tem
`--backup/--restore/--list`, nem o manifesto, nem a retenção. O `README.md:55-57`
fala de restore no GDrive, não em HF; `COMECE_AQUI.md` não menciona HF backup.

Correção mínima: commitar o script (e `.mcp.json`/`AGENTS.md`, se forem de uso
normal) e documentar o comando no COMECE_AQUI/DEPLOYMENT, com o repo privado e o
token. Sem isso, qualquer trecho de doc sobre "restore via HF" é aspiracional.

### F2 — O instalador real não é documentado; os documentos descrevem caminhos inexistentes (Crítico)

`scripts/omnimind_install.sh` faz o caminho de ponta a ponta: cria state/venv
(omnimind + pyphi via `requirements-iit4.txt`), instala Rust se faltar, compila
14 bins + gemelo, compila llama-server se `nvcc` existir, restaura se
`OMNI_BACKUP_ROOT` informado e state vazio, gera units systemd
(`scripts/omnimind_systemd_units.py`) ou usa supervisord/script, e roda
verificação com `--verify`. Ele é mencionado em apenas um lugar:
`docs/design/PUBLIC_PRIVATE_SEPARATION.md:103` (design, não onboarding).

Enquanto isso:

- `DEPLOYMENT.md:45` usa `target/release/omnimind-sovereign-daemon`; não há bin
  nem crate com esse nome nos bins listados em `target/release`.
- `DEPLOYMENT.md:69,75,256-258` usam `/content/omnimind-kilombo-sovereign`
  (diretório inexistente neste repo/VM) para o fallback Python e para copiar
  data/runtime_config.
- `DEPLOYMENT.md:130-134` ensina a criar units à mão; o repo tem
  `deploy/systemd/` com 5 units (backup supervisor, erika server, gemelo daemon)
  e o installer gera as demais. Uma leitora nova tem duas fontes conflitantes.
- `COMECE_AQUI.md` não menciona o installer nem o gerador de units.

Impacto: o novato segue o caminho manual, falha em bin/path inexistente, ou
duplica trabalho. O installer também não roda `cargo test` (só build), então
`--verify` não substitui testes.

Correção mínima: virar o installer o caminho oficial no COMECE_AQUI (com
`--no-build/--no-restore` para quem já buildou) e corrigir/remover do
DEPLOYMENT os caminhos `omnimind-sovereign-daemon` e
`omnimind-kilombo-sovereign`, apontando para `deploy/systemd` +
`omnimind_systemd_units.py`.

### F3 — Quatro raízes de run, nenhuma uma única fonte de verdade (Alto)

Valores encontrados:

1. `/content/omnimind_env.sh:3` → `/content/omnimind-native/data/run`.
2. `scripts/start_standalone_stack.sh:14` → `${REPO_ROOT}/data/run`.
3. `scripts/omnimind_boot_restore.sh:33` → `${HOME}/.local/share/omnimind/run`.
4. `config/backup_supervisor.example.json` e o config live
   `/tmp/omnimind/backup_supervisor.json` → `/tmp/omnimind/run/...`;
   `docs/design/BACKUP_RUNTIME_DBS.md:20` fala de `/tmp/omnimind/run/*/state.sqlite`.

Aqui `/tmp/omnimind/run` é symlink para `data/run`, o que mascara o problema. Em
VM/máquina nova sem esse symlink, o serviço escreve em `data/run` e o restore/
backup lê `/tmp/omnimind/run` (ou vice-versa), resultando em "restore feito" e
runtime vazio — ou backup que não contém o que o serviço gravou.

Impacto: restore/backup silenciosamente fora do estado vivo; o doctor também
defaults para `$TMPDIR/omnimind/run` (`scripts/omnimind_runtime_doctor.py:16,36-43`),
então sem `OMNIMIND_RUN_ROOT` reporta todos `absent` (observado).

Correção mínima: definir `OMNIMIND_RUN_ROOT=${OMNIMIND_RUN_ROOT:-$REPO_ROOT/data/run}`
como único default no installer, launcher, boot restore e config de backup;
documentar a exceção `~/.local/share/omnimind/run` apenas para máquina real
sem `/content`. Adicionar `scripts/omnimind_path_report.py` que imprime as 5
raízes efetivas e avisa se divergem.

### F4 — HF_TOKEN, repo privado e permissões não são documentados (Alto)

- Nenhum doc de onboarding menciona `HF_TOKEN`, `hf auth login`, escopo de
  escrita em dataset privado, ou que o repo `<seu-usuario-hf>/omnimind-native-runtime-backups`
  precisa existir. O único `HF_TOKEN` em docs é em `GIT_SYNC.md` (sync dev) e
  `knowledge/hf_auth.py` (leitura).
- `scripts/omnimind_hf_backup.py` usa `HfApi()`/`hf_hub_download` sem tratar
  401/403; o erro vem como exceção crua no `--loop` (stderr) e não no alerta.
- `/content/load_secrets.sh` é `0644`. `SECURITY.md` exige segredos com 0600 e
  `.env` 0600; `omnimind_env.sh` só fonta esse arquivo se existir.
- Não há instrução de montar `/content/drive` (GDrive) para o boot restore, nem
  de criar o folder privado, nem de diferenciar GDrive (boot) de HF (tar).

Impacto: sem token/repo, o novato vê falha genérica; com token em arquivo
legível por outros usuários da VM, vazamento; e não sabe qual backend usar para
quê (GDrive vs HF).

Correção mínima: seção "Credenciais e backups" com:
`hf auth login` (ou `HF_TOKEN` em arquivo 0600), criação do dataset privado,
variável `OMNIMIND_HF_BACKUP_REPO`, e uma tabela GDrive (boot, manifesto por
arquivo) vs HF (tar, retenção 2–3, até 10 GiB). Adicionar `chmod 600
/content/load_secrets.sh` no installer e checagem de modo no doctor/security.

### F5 — Backup HF: default mudou para True, mas os backups existentes são sem Parquet (Alto)

Evidência:
- `omnimind_hf_backup.py` hoje tem `--no-parquet` (`store_false`) e
  `set_defaults(include_parquet=True)`; um backup novo inclui `parquet/`.
- O manifesto do backup mais novo (`20261223T130128Z`) tem
  `include_parquet=False`, `copied_files=426`, `sqlite_checked=24`, tar
  1.244.464.709 bytes. O segundo (12:51) também foi feito com a versão antiga
  (`false`).
- `mesh/state.sqlite` está no tar (é arquivo sob `run/`), mas
  `mesh/parquet/` e `integration-loop/federation/parquet/` não, nesses backups.
- `docs/design/BACKUP_RUNTIME_DBS.md:20` descreve o supervisor GDrive (que
  inclui lags); nenhum doc do HF avisa que os backups atuais não têm parquet.

Impacto: restaurar um dos backups atuais devolve os SQLite canônicos (incl.
`mesh/state.sqlite`) mas não o lake 464D/federação; o serviço reconstrói o que
der. Para um novato, "restore completo" é uma ilusão se ele assumir que o tar
tem o lake.

Correção mínima: documentar que (a) o código atual default True, (b) os backups
existentes são false, e (c) para restaurar um backup false sem perder o lake é
preciso re-backup com parquet ou aceitar a perda; no `--restore`, checar
`manifest.include_parquet` e avisar/recusar se o operador esperava lake. O
`--dry-run` deve imprimir `include_parquet` e a lista de diretórios parquet.

### F6 — Restore HF: tem guarda/dry-run/integridade, mas apaga o pré-restore e não tem machine_id/report (Alto)

Evidência (script atualizado em 13:23; 18.368 bytes):
- `--dry-run`: verifica SHA e retorna; não imprime plano completo nem confere
  parquet.
- `--force`: permite restaurar com serviços rodando; sem `--force`,
  `pgrep -f "omnimind-.*-service"` recusa.
- Antes de trocar, faz `shutil.copytree` do run extraído para um staging
  `.hf-restore-<ts>`; se o alvo existe, move para `.pre-restore-<ts>`; após
  `os.replace`, **remove o `.pre-restore-*` com `shutil.rmtree`**. Ou seja: o
  script preserva o estado anterior apenas se o operador mover o alvo para fora
  do caminho antes (o script não vê alvo e não apaga nada); a cópia que ele
  mesmo cria é destruída.
- Depois da troca, faz `integrity_check` em cada SQLite extraído (aceita o aviso
  legado `NULL value in ...`), mas não escreve `_RESTORE_REPORT.json`, não
  confere `machine_id`/host, não confere metadados Parquet e não restaura
  arquivos não-SQLite de `monitor/` (só `*.sqlite`).
- Teste end-to-end: com `--force` e alvo temporário, baixou/extraiu o tar de
  1,24 GB, passou pela integridade e chegou a ~1,1 GB em staging; morto em
  560 s na cópia final. O restore completo leva >9 min e precisa de disco para
  tar + extração + staging.

Impacto: o guarda de serviços é útil, mas o `--force` e a remoção do
pré-restore significam que um operador apressado pode perder o estado anterior;
não há rastro estruturado. O restore de 1,7 GB de `mesh/state.sqlite` é lento
e o alvo temporário deve ser grande.

Correção mínima: (a) não apagar `backup_old` — mover para
`.pre-restore-<ts>` e manter (ou comprimir) até confirmação; (b) escrever
`_RESTORE_REPORT.json` com stem, SHA, `sqlite_verified`, parquet e timings;
(c) checar `machine_id`/hostname no manifesto e recusar com
`--allow-foreign-machine`; (d) no `--dry-run`, imprimir `include_parquet`,
nº de SQLite/Parquet e o alvo; (e) documentar que `--force` bypassa o guarda e
que o alvo deve estar fora do serviço.

### F7 — Boot restore: backend só GDrive/local, root default errado, config inexistente (Alto)

Evidência:

- `omnimind_boot_restore.sh:33-36` default run root
  `$HOME/.local/share/omnimind/run` e GDrive
  `/content/drive/MyDrive/omnimind_native_backups/runtime`; `:108` sai com 2 se
  a pasta GDrive não existir.
- Ele chama `omnimind_backup_restore.py`, que não tem opção de HF; o restore HF
  é outro script (não versionado).
- `config/backup_supervisor.runtime.json` não existe (gitignored; só `.example`,
  com `/tmp/omnimind/run` e GDrive placeholder). `omnimind_install.sh` só passa
  `--gdrive-root` quando `OMNI_BACKUP_ROOT` é informado; sem ele, `RESTORE=1`
  não roda.
- `docs/design/BACKUP_SUPERVISOR.md:155` fala de restore em `/tmp/omnimind/run`.

Impacto: "restore no boot" não é chute-um-comando: exige config criada, GDrive
montado e root alinhado; caso contrário o boot pula (exit 0 com
`skipped_live_data` ou 2/3) e o runtime começa vazio sem entender por quê.

Correção mínima: um `config/backup_supervisor.runtime.json` exemplo versionado
(fora do git? se for com segredos/caminhos, um `config/README` + gerador no
installer), default de run root coerente com o installer, e um `--backend hf`
no boot restore (ou wrapper) que chame o script HF com os guards de F6.

### F8 — O launcher standalone subibe sem garantir bins/dirs/saúde (Alto)

Evidência:

- `scripts/start_standalone_stack.sh:26-44`: para cada serviço, `if [[ -x "$exe" ]]
  && ! pgrep ...`; se o bin não existe, silenciosamente não sobe. O `echo`
  final diz "stack started" sem verificar nada.
- `:33-43` gemelo com `--kernel-ternary-write
  ${REPO_ROOT}/runtime_config/kernel_ternary/ternary` e `.../ternary_state`, mas
  nunca `mkdir -p runtime_config/kernel_ternary`. Observado: 16 ticks falhando
  com `No such file or directory`.
- `:46-50` sobe uvicorn sem sourcear `/content/omnimind_env.sh`; port/upstream
  defaults podem conflitar; não sobe llama-server em `:8098` nem o loop de backup HF.
- Não há espera por `/health`, nem `curl` de verificação, nem print de PIDs/logs.

Impacto: o novato vê "started" e um `/health` possivelmente ok, mas daemons
ficam em ticks falhantes; o gemelo em observer/echo não grava kernel ternary;
e ele não tem como saber quais bins faltaram.

Correção mínima: no launcher, (a) `mkdir -p runtime_config/kernel_ternary`
(ou remover o caminho e usar tmp), (b) lista explícita de bins esperados e
`exit 1` listando faltantes, (c) source do env canônico se existir
(`set -a; . /content/omnimind_env.sh; set +a`) com override, (d) esperar
`/health` e o doctor e imprimir um resumo (PID, porta, upstream, log paths).
Torne o "started" condicional a health 200.

### F9 — Launcher não propaga o env canônico; defaults divergentes (Alto)

Evidência:

- `/content/omnimind_env.sh` exporta `OMNI_SERVER_MPS_BIN`,
  `OMNI_SERVER_STEER_BIN`, `OMNIMIND_RUN_ROOT`, `OMNIMIND_COUPLE_SPIKING_BOUNDED`,
  `ERIKA_*`, `OMNI_PYTHON`, `OMNIMIND_HF_BACKUP_REPO`; nada no repo referencia
  esse arquivo (só `AGENTS.md`, não versionado).
- O launcher `scripts/start_standalone_stack.sh:14-22` define defaults de
  `OMNIMIND_RUN_ROOT`/`OMNIMIND_COUPLE_SPIKING_BOUNDED`/`ERIKA_*` e sobe uvicorn,
  mas **não** fonta `/content/omnimind_env.sh`; logo
  `OMNI_SERVER_MPS_BIN`/`OMNI_SERVER_STEER_BIN` não chegam ao processo (a não
  ser que o usuário exporte antes). O mesmo vale para units geradas.
- O processo uvicorn em execução (`/proc/<pid>/environ`, nomes apenas) **tem**
  `OMNI_SERVER_MPS_BIN`, `OMNI_SERVER_STEER_BIN`, `OMNIMIND_COUPLE_SPIKING_BOUNDED`,
  `OMNIMIND_RUN_ROOT` e `HF_TOKEN` — foi iniciado com o env. Isso não invalida o
  problema: um start novo pelo launcher perde a propagação.
- `server/t0_prefill_gate.py:14` e `server/homeostatic_coupling.py:36` default
  para `~/.local/share/omnimind/mps/mps.bin`; `AGENTS.md:38` e o env file usam
  `/tmp/omnimind/erika27b/mps.bin`; `build_llama_cb_eval.sh` só imprime a
  variável. Três caminhos.
- `OMNI_SERVER_STEER_BIN` aponta para `runtime_config/steer_state.bin`, que é
  gitignored (`.gitignore` tem `runtime_config/`) e não é gerado por passo
  documentado; se não existe, o patch ignora steering em silêncio (`71-91`).
- `OMNIMIND_COUPLE_SPIKING_BOUNDED` é lido em `loop_engine.rs:526` (default
  true desde 2026-12-21); units geradas pelo installer podem não propagar
  overrides do env file.

Impacto: em um start novo pelo launcher, T0/steering/coupling podem ficar off
sem aviso; a ablação `=0` pode não ser aplicada se o serviço não herdar o env.

Correção mínima: o launcher e as units devem carregar o env canônico
(`source`/`EnvironmentFile=`) com override, e o doctor deve checar presença
dessas vars nos processos e reportar "MPS/steer/coupling: off (env não herdado)".
Padronizar um só caminho de mps.bin (e criar o diretório no build/launcher) e
documentar a construção do steer matrix (`build_steer_matrix.py`) + formato de
cabeçalho (12 bytes) e como verificar que o steering entrou no binário.

### F10 — Patch commitado sem Nemotron e versão de trabalho corrompida (Crítico)

Evidência:

- `git show HEAD:patches/llama_cb_eval.patch` tem só o prefixo `l_out-`
  (0 ocorrências de `nemotron`). Ele aplica limpo em llama.cpp `main 7013832`
  (worktree limpo + `git apply --check` → `COMMITTED_APPLIES`).
- A árvore de trabalho modificou o patch para adicionar o hook Nemotron
  (`else if (std::strncmp(t->name, "nemotron_h_block_out-", 21) == 0)`), mas o
  arquivo ficou corrompido: a segunda hunk ainda declara
  `@@ -1769,6 +1888,17 @@` (linha 147) com contagem antiga;
  `git apply --check patches/llama_cb_eval.patch` → `error: corrupt patch at
  line 147`.
- O `git diff` completo (repo + Nemotron, gerado do working tree) aplica limpo
  (`COMBINED_APPLIES`). O build em `/content/llama.cpp` só funcionou porque as
  duas alterações foram aplicadas manualmente e `llama-server` foi recompilado.
- `AGENTS.md:51` e `docs/TEORIA_PSICO_AFETIVA...:283` afirmam suporte a
  `nemotron_h_block_out-` e cita `mps.bin [52, 2688]`; com o patch commitado isso
  não é reproduzível; com o patch de trabalho o build não aplica.

Impacto: um clone novo recebe o patch commitado (válido, sem Nemotron) e o build
roda, mas a captura Nemotron não acontece; quem usa a árvore de trabalho recebe
um patch corrompido e o build script falha em `git apply --check`. É bloqueante
P0 para o caso Nemotron e para a reprodutibilidade do patch.

Correção mínima: (a) regenerar o patch a partir do diff válido — no repo
llama.cpp, `git diff common/common.cpp > /content/omnimind-native/patches/llama_cb_eval.patch`
(ou ajustar o header da segunda hunk para a linha/contagem reais); (b) commitar;
(c) validar em worktree limpo com `git apply --check` e, idealmente, um smoke com
tensor fictício/Nemotron; (d) no build script, após aplicar, checar
`grep -q nemotron_h_block_out common/common.cpp` e falhar claro se não houver;
(e) adicionar log de camadas hookadas e erro se `max_layer` ficou -1. O hunk
Nemotron é:

```cpp
+    } else if (std::strncmp(t->name, "nemotron_h_block_out-", 21) == 0) {
+        layer_idx = std::atoi(t->name + 21);
+    } else {
```

### F11 — Build llama.cpp: arquitetura hardcoded, sem toolkit/verificação (Médio)

Evidência: `scripts/build_llama_cb_eval.sh:12-14` default
`OMNI_CUDA_ARCH=89` (Ada/L4); `:18-28` clone `main`, aplica patch só se
`git diff --quiet -- common/common.cpp`, cmake com `-DGGML_CUDA=ON
-DCMAKE_CUDA_ARCHITECTURES=89`, build `llama-server`. Não instala CUDA/nvcc,
não detecta GPU (Hopper 90/Blackwell 120), não verifica se o patch efetivamente
entrou (só não-aplica se houver diff local — e aí monta server sem cb_eval),
não roda smoke de `mps.bin`, não valida `OMNI_LLAMA_CPP_DIR`. Aqui o build manual
com o diff completo funcionou (`llama-server` ligado, exit 0), mas isso não
valida o script do repo: ele usaria o patch corrompido/sem Nemotron.

Impacto: em GPU diferente, build falha ou produz kernels errados; com tree
dirty, o server sobe sem captura e o diagnóstico é "mps.bin não atualiza".

Correção mínima: default arch vazio/derivado de `nvidia-smi` (ou lista
80;89;90;120), checar `nvcc`/CUDA com mensagem clara, rodar `git apply --check`
e verificar presença do símbolo/hook (ex.: `grep`/`strings` no objeto), e opcional
`--smoke` que roda 1 token com `OMNI_SERVER_MPS_BIN` e valida dims/meta.
Documentar instalação do CUDA toolkit e a escolha de arch por GPU; não construir
com tree dirty.

### F12 — Venvs: três histórias contraditórias (Médio)

Evidência:

- `README.md:120-130` / `README.en.md:103-108`: omnimind 3.12,
  `/content/venvs/quantum3` 3.11, `requirements-quantum.txt`.
- `requirements-iit4.txt`: pyphi 2.0 via git, Python >=3.13, venv sugerido
  `/content/venvs/pyphi`, separado do omnimind 3.12.
- `scripts/omnimind_python_env.sh:7` fixa `/usr/bin/python3.12`; `:9-10` usa
  `uv` (não documentado como pré-requisito).
- Realidade: omnimind 3.13.18 (com pyarrow/hub/duckdb/fastapi); pyphi
  3.13.18 com pyphi 2.0.0rc5.dev74 e **sem** pyarrow/hub/duckdb.
- `scripts/omnimind_install.sh:52-63` roda `omnimind_python_env.sh` (3.12) e
  depois cria `/content/venvs/pyphi` com `python3.13` + `requirements-iit4.txt`.
- `/content/venvs/pyphi` não tem pyarrow/hub: rodar o backup HF com esse venv
  falha em import; o script deve ser rodado com o venv omnimind.

Impacto: o novato escolhe um venv por doc e fica com dependência faltante ou
versão diferente da testada; não sabe qual interpreter usar em cada comando
(backup, knowledge, IIT, Erika).

Correção mínima: tabela "script → venv → interpreter → verificação", uma vez,
com os versões reais (ou política explícita de suportar 3.12/3.13). Fazer
`omnimind_python_env.sh` aceitar `--python`, verificar imports finais e criar/
verificar o venv pyphi a partir de `requirements-iit4.txt` (não
`requirements-quantum.txt`, que parece legado). Documentar `uv` como pré-requisito
(como o installer já assume) e que o backup HF usa o venv omnimind.

### F13 — Testes/build: o comando do CI passa, mas as docs não o ensinam (Médio)

Evidência:

- `COMECE_AQUI.md:45-63`: "NÃO use cargo test cru", lista 7 crates, status
  2026-12-08 (9+2+22+8+150+20+20), e diz `omnimind-py` via Python. O workspace
  tem 36 membros (inclui `omnimind-vector`, `omnimind-telemetry`,
  `omnimind-shm`, `omnimind-bus`, `dlport/*`, etc.) e o CI roda
  `cargo test --workspace --exclude omnimind-py` (`ci.yml:53`) mais
  `-p omnimind-bayesian --features system-blas` e o pytest PyO3. O comando de
  uma linha não está em nenhuma doc de onboarding.
- Executado: `cargo test --workspace --exclude omnimind-py` → **exit 0**, todos
  os alvos `test result: ok` (alguns crates com 0 testes).
- Executado: `cargo test --workspace` (inclui `omnimind-py`) → **exit 101** no
  link: `undefined symbol: PyErr_WriteUnraisable`, `Py_IsFinalizing` etc.
  A armadilha do `extension-module` é real.
- Executado: `cargo build --release` → **exit 0**; 16 bins
  `omnimind-*-service` (incl. `kernel-engines-service`) +
  `omnimind-gemelo-daemon` + `libomnimind_native.so`. O launcher espera 14 dos
  16.
- `COMECE_AQUI.md:16` lista `build-essential clang lld pkg-config libssl-dev`,
  mas o CI instala também `libopenblas-dev liblapack-dev` para o feature
  `system-blas`; falta `cmake/ninja` (llama), `nvcc`/CUDA (GPU), `python3-dev`,
  `uv`, `sqlite3` (uso), e não fala de tempo/disco (`target/` já 37 GB aqui).
- `COMECE_AQUI.md:72-80` usa `pip install maturin` sem dizer se é o venv do
  sistema; o installer usa `PYO3_PYTHON` + symlink para site-packages, não wheel.
- Executado: `maturin build --release` em `crates/omnimind-py` gerou
  `omnimind_native-0.1.0-cp314-...whl` em `target/wheels` (repo), não cp313;
  o venv é 3.13.18 e **não tem pip**. O comando da doc (`pip install
  ../../target/wheels/...`) falha ou instala um wheel incompatível; use
  `--interpreter /content/venvs/omnimind/bin/python` e `uv pip`.
- Não há verificação dos bins (a mesma lacuna de F8).

Impacto: `cargo test` cru falha no link (documentado), mas o comando correto de
uma linha é desconhecido; build falha por pacote faltante em máquina limpa; o
novato não sabe se os bins foram gerados (e o build gera 16, não 14).

Correção mínima: substituir §3 por: "um comando (o do CI) + extras", tabela de
pacotes por objetivo (test / build / llama GPU / bindings), tempo e disco
esperados, e um bloco "verificação pós-build" com os 14 nomes do launcher, o
binário extra `kernel-engines-service` e o pytest PyO3. Manter a nota sobre
`cargo test` cru como armadilha, não como procedimento.

### F14 — DEPLOYMENT: units/bins/caminhos inconsistentes com o repo (Médio)

Evidência: Mode 1 referencia `omnimind-sovereign-daemon`,
`/content/omnimind-kilombo-sovereign` (inexistente) e um fallback Python em
`src.daemon.omnimind_daemon`; Mode 2 instala esses dois bins e copia data dali;
`deploy/systemd/` tem 5 units (backup supervisor ×3, erika, gemelo) e o installer
gera 14+ via `omnimind_systemd_units.py`; `Type=notify` pode não ser suportado
pelo binário (não verificado); troubleshooting sugere `pip install -e
/content/omnimind-native` (o projeto não é instalado como pacote edtable nos docs).

Impacto: em máquina real, o guia leva a units que não existem ou a bins
ausentes; o caminho gerado pelo installer é o que funciona, mas não é o que o
doc ensina.

Correção mínima: reescrever Mode 2 em torno de `omnimind_install.sh
--supervisor systemd` + `omnimind_systemd_units.py`, listar as units geradas,
remover `omnimind-sovereign-daemon`/`kilombo-sovereign`, e incluir venv/llama/
restore no caminho de máquina real. Se manter units manuais, marcá-las como
"exemplo/legado" e apontar o gerador.

### F15 — Doctor: default errado, sem gemelo, sem explicar fallback (Médio)

Evidência:

- `scripts/omnimind_runtime_doctor.py:16,36-43`: default
  `$OMNIMIND_RUN_ROOT` ou `$TMPDIR/omnimind/run`. Sem env/TMPDIR customizado,
  aponta para outro lugar; aqui `/tmp/omnimind/run` é symlink para `data/run`,
  mas em máquina nova não é.
- Executado sem `--run-root`: 14 `absent`, overall `degraded`, exit 2 — mesmo
  com 14 serviços rodando em `data/run`. Falso negativo.
- Executado com `--run-root data/run --interval 1`: 13 `operational`,
  `shadow` `degraded`, 1 WARN legado em `mesh_cycles.loss_max`, overall
  `degraded`, exit 2. O shadow tem `cycles_ok=0`, `cycles_failed=798`,
  `shadow_ticks=23.804` e `domain.degraded_reasons` =
  "primário ausente (... observador de fallback — estado principal não
  materializado". O doctor não imprime essa razão; ela está em
  `metrics.json`/`shadow_ticks.reason`.
- Executado com `--run-root data/run --interval 0` (outra janela de probe):
  13 `operational` + 1 `failed` (workspace: cycles 761→761, DB growth 0,
  `frame_cycle DB=761 != frame=762`), `shadow` operational, overall `failed`,
  exit 1. O workspace falhou porque o probe caiu entre ciclo/DB/frame; o
  shadow operacional aqui mostra que "degraded" não é estável.
- Portanto o doctor não tem um resultado fixo: depende da janela de probe e da
  consistência ciclo/metrics/DB/frame. Isso reforça a necessidade de repetir/
  ignorar workspace em um único tick e de expor o motivo, não de prometer
  "13 operational + shadow degraded".
- `SERVICES` tem 14 chaves (integration-loop…shadow) e não `gemelo`; o daemon
  `omnimind-gemelo-daemon --mode observer` não é checado (nem PID, nem log, nem
  DB de monitor).
- O WARN diz "motivo deve estar em domain.degraded_reasons", mas o motivo não
  é impresso; o operador vê só "degraded".

Impacto: o operador vê "degraded" global e não entende que é fallback esperado;
o gemelo com falha de kernel write é invisível; falso "absent" confunde. Além
disso, o resultado é instável (shadow pode ser degraded ou operational;
workspace pode ser failed em ticks sem avanço), então um único exit 2/1 não deve
ser lido como "serviço morto"; repetir e ler o motivo.

Correção mínima: default = `$REPO_ROOT/data/run` (ou exigir env com mensagem);
incluir `gemelo` (PID via pgrep, log tail,
`data/monitor/sovereign_gemelo_runtime.sqlite`, últimos ticks de kernel
ternary); no entry de shadow, trazer `reason` e marcar estado
`degraded_observer_fallback` separado de `degraded_falha`; overall
`operational_with_fallback` quando só fallback; imprimir WARN legado como INFO.
Rodar 2–3× com `--interval 0/1` e reportar o pior caso; não usar o exit único
como health; tratar workspace failed por timing como WARN se os outros
serviços avançam, ou explicar a janela. Documentar `--interval`/tempo de
execução (14 serviços × probe).

### F16 — `.mcp.json`/AGENTS.md não versionados e absolutos (Baixo)

`.mcp.json` (untracked) aponta para `/content/venvs/omnimind/bin/python` e
`/content/omnimind-native/...`, só define `OMNIMIND_RUN_ROOT`, e não inclui env
de HF para o servidor HF; não há instrução de qual cliente lê esse arquivo nem
de validar os servidores. Os docs `MCP_STATE_READONLY.md`/`HYPERGRAPH_MCP.md`
mostram exemplos, mas não dizem "copie para .mcp.json do seu cliente". Em clone
novo, o arquivo nem existe.

Correção mínima: versionar um `.mcp.json.example` com placeholders
`${OMNI_MCP_PYTHON}`/`${OMNI_RUN_ROOT}`, documentar o cliente e um smoke de cada
servidor (inicializar/listar tools), e manter `AGENTS.md` versionado se for
instrução de agente.

### F17 — Falta troubleshooting do dia a dia (Baixo)

Sem seção cobrindo: `cargo: command not found` depois de rustup (o COMECE tem,
mas só para Colab), `uv: command not found`, `nvcc: not found`, patch não aplica
(`git apply` vs dirty tree), 401/403 HF, GDrive não montado, `data/run` vazio
após restore, 14 bins mas `start` diz ok sem nada, porta 8081 em use,
`/proc/omnimind` ausente (esperado), shadow degraded por primário ausente
(esperado), gemelo com falha de write em diretório inexistente (F8). Cada um
com "sintoma → comando → causa → correção".

### F18 — Claims de status sem provenance (Baixo)

`COMECE_AQUI.md:62-63` (todos os 7 crates, 2026-12-08), `:184-186` (18 passed
pytest), `:266-273` (14 serviços/OVERALL operational), `README.md:141-167`
(implementado/ausente). São snapshots; alguns já divergem do estado atual
(pyphi 2.0 vs 1.2, omnimind 3.13 vs 3.12, build incompleto). Recomendado:
cada claim com data + commit + comando/verbo de verificação, ou mover para
`docs/STATUS_*` gerado.

---

## 3. Melhorias concretas (priorizadas)

| P# | Ação | Effort | Impacto | Por quê |
|---|---|---|---|---|
| P0 | Regenerar/corrigir `patches/llama_cb_eval.patch` (header/hunk + hook Nemotron) e commitar; validar em worktree limpo | S | Crítico (build/Nemotron) | F10 |
| P1 | Commitar `omnimind_hf_backup.py`, `.mcp.json.example`, `AGENTS.md` (se mantido) e fazer o installer o caminho oficial | P | Desbloqueia restore HF e MCP | F1/F2/F16 |
| P2 | Um único `OMNIMIND_RUN_ROOT` + `omnimind_path_report.py`; alinhar boot restore/config/launcher | S | Alto | F3/F7/F15 |
| P3 | Reescrever restore HF com `--dry-run`, `--yes`, guards de processos, staging, integridade pós, `_RESTORE_REPORT.json` e **não apagar** o pré-restore; reusar `omnimind_backup_restore.py` | M | Crítico para segurança | F6 |
| P4 | Default `include_parquet=True` no backup HF (já é o código) + avisar quando o backup existente é `false` e refletir no alerta/manifesto | P | Alto (dados) | F5 |
| P5 | Launcher: `mkdir -p runtime_config/kernel_ternary`, lista de bins obrigatória, source do env, wait/health, resumo; exit != 0 se algo faltar | S | Alto | F8/F9 |
| P6 | Log de camadas hookadas, smoke `mps.bin` dims e checagem pós-apply no build script (sem mexer no patch, que é P0) | S | Alto (Nemotron) | F10/F11 |
| P7 | Tabela de venvs/interpreter/script + verificação de imports; `python_env.sh --python`; pyphi via `requirements-iit4`; documentar `uv` | S | Médio | F12 |
| P8 | Testes/build: documentar `cargo test --workspace --exclude omnimind-py` (e extras), pacotes por objetivo, tempo/disco, verificação dos 14 bins + `kernel-engines-service` + pytest PyO3 | S | Médio | F13 |
| P9 | Reescrever DEPLOYMENT Mode 1/2 em cima do installer/gerador de units; remover caminhos inexistentes | M | Médio-Alto | F14 |
| P10 | Doctor: default correto, incluir gemelo, expor `reason`/fallback, overall com fallback; timeout/interval documentado | S | Médio | F15 |
| P11 | Troubleshooting oficial (sintoma→comando→causa→correção) com os cenários de F17, incluindo restore lento e patch corrompido | S | Médio | F17 |
| P12 | Claims de status com data/commit/comando; `docs/STATUS` gerado ou remover | P | Baixo | F18 |

Ordem recomendada: P0 → P1 → P3/P4 (dados/restore) → P5/P6 (runtime real) →
P2/P10 (diagnóstico) → P7/P8/P9/P11/P12 (docs e homologação).

---

## 4. Trechos prontos

> Estes trechos são propostas para serem colados e validados. Os comandos que
> não foram executados neste audit estão marcados como tal; não os trate como
> resultado medido.

### 4.1 `COMECE_AQUI.md` (português) — novo §0.5 e substituições

#### 0.5 Instalação do zero (caminho recomendado)

```
Pré-requisitos (Ubuntu/Debian/Colab Linux):
  build-essential pkg-config libssl-dev clang lld cmake ninja-build git curl uv
  python3.12 python3.12-venv python3-dev   # ou python3.13, ver nota de versão
  Opcional GPU: CUDA toolkit com nvcc (para llama.cpp). Confirme: nvcc --version

# 1) Rust (rustup) — o PATH precisa ser atualizado no MESMO shell
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
source "$HOME/.cargo/env"
rustup default stable
cargo --version && rustc --version

# 2) Código
git clone https://github.com/fahbrain-omnimind/omnimind-native
cd omnimind-native
export PYO3_USE_ABI3_FORWARD_COMPATIBILITY=1

# 3) Testes: UM comando (o mesmo do CI). `cargo test` cru falha no link
#    do omnimind-py (extension-module) — não é o caminho.
cargo test --workspace --exclude omnimind-py
# extras: cargo test -p omnimind-bayesian --features system-blas
#         (PyO3) maturin build + pytest veja §4/§5

# 4) Binários de release
cargo build --release
# verifique os bins esperados; o launcher NÃO avisa se faltar algum:
for s in integration-loop workspace kernel-core mesh ternary septenary vector \
         admissibility shm affect bayesian consciousness iit shadow; do
  test -x "target/release/omnimind-${s}-service" || echo "FALTANDO: omnimind-${s}-service"
done
test -x target/release/omnimind-gemelo-daemon || echo "FALTANDO: gemelo-daemon"

# 5) Venv do sistema (o script atual fixa /usr/bin/python3.12 e não tem --python;
#    para 3.13, crie o venv à mão e instale requirements.txt com uv)
bash scripts/omnimind_python_env.sh
/content/venvs/omnimind/bin/python -c \
  "import fastapi, uvicorn, duckdb, pyarrow, huggingface_hub; print('venv ok')"

# 6) Bindings PyO3 (o venv do sistema não tem pip; use uv)
uv pip install --python /content/venvs/omnimind/bin/python maturin
cd crates/omnimind-py
# sem --interpreter, o maturin pode gerar um wheel cp314 (incompatível com o venv 3.13)
maturin build --release --interpreter /content/venvs/omnimind/bin/python
ls ../../target/wheels/omnimind_native-*.whl   # confira o tag cp313
uv pip install --python /content/venvs/omnimind/bin/python \
  ../../target/wheels/omnimind_native-*.whl
cd ../..

# 7) Stack standalone (precisa do upstream :8098 se for usar llama-server)
export OMNIMIND_RUN_ROOT="$PWD/data/run"
export OMNI_SERVER_MPS_BIN=/tmp/omnimind/erika27b/mps.bin
export OMNI_SERVER_STEER_BIN="$PWD/runtime_config/steer_state.bin"
mkdir -p runtime_config/kernel_ternary /tmp/omnimind/erika27b
bash scripts/start_standalone_stack.sh
curl -fsS http://127.0.0.1:8081/health
```

Notas para o novato:

- `scripts/omnimind_install.sh` é o atalho que faz build+venvs+restore+units;
  ele **não roda `cargo test`** e só restaura se passar `--backup-root` e o state
  estiver vazio. Prefira o caminho acima para entender cada etapa; use o
  installer para deixar tudo pronto.
- Se `cargo build --release` for a primeira vez, espere minutos e muitos GB em
  `target/`; não interrompa no meio.
- `/proc/omnimind` ausente em container/VM não é falha: o runtime usa `/proc`
  nativo (`vm_native_proc`). Kernel-space real é QEMU/maquina real.
- Se `runtime_config/kernel_ternary` não existir, o gemelo loga falha de write
  a cada tick (não fatal, mas polui). Crie o diretório (ver §4.1.1).

#### 4.1.1 Substituir o trecho de restore/health (novo §15)

```
# Backup/restore canônico (HF privado) — o script precisa estar versionado
# e o token com escrita no dataset privado:
export OMNIMIND_HF_BACKUP_REPO=<seu-usuario-hf>/omnimind-native-runtime-backups
export HF_TOKEN=...            # nunca commitar; arquivo 0600
/content/venvs/omnimind/bin/python scripts/omnimind_hf_backup.py --list

# backup manual (um-off):
/content/venvs/omnimind/bin/python scripts/omnimind_hf_backup.py --backup

# restore: o script atual tem --dry-run/--force e integrity_check durante o
# restore, mas apaga o .pre-restore-* que ele mesmo cria e não tem
# machine_id/_RESTORE_REPORT. Pare os serviços, MOVA o run vivo para fora do
# alvo (o script não apaga um alvo que não existe) e só então restore:
pgrep -af 'omnimind-.*-service|omnimind-gemelo-daemon' && echo "pare os serviços"
mv data/run "data/run.pre-hf-restore.$(date -u +%Y%m%dT%H%M%SZ)"
# restore (não dry-run; --dry-run apenas verifica SHA e não confere parquet)
/content/venvs/omnimind/bin/python scripts/omnimind_hf_backup.py --restore \
  --stamp 20261223T130128Z

# valide (o script não escreve _RESTORE_REPORT.json; repita a checagem):
/content/venvs/omnimind/bin/python - <<'PY'
import sqlite3, pathlib
for p in pathlib.Path('data/run').rglob('*.sqlite'):
    con = sqlite3.connect(f'file:{p}?mode=ro', uri=True)
    ok = con.execute('PRAGMA integrity_check').fetchone()[0]
    print(('OK  ' if ok == 'ok' else 'FAIL'), p)
PY
# esperado: todos OK; e data/run/mesh/state.sqlite presente.
# O backup mais novo tem include_parquet=False: NÃO traz mesh/parquet nem
# federation/parquet. Para o lake 464D, use um backup feito sem --no-parquet
# (o código atual default True) ou aceite a reconstrução do lake.
# Tempo/disco: ~1.2 GB tar, 1.7 GB mesh/state.sqlite; >9 min e staging grande.
```

#### 4.1.2 Ajustes pontuais no COMECE_AQUI

- §2: acrescentar "o build gera bins `omnimind-<svc>-service`; confirme com o
  loop da §0.5" e remover a ideia de que só bins de exemplo existem.
- §3: trocar a lista de 7 crates por:
  `cargo test --workspace --exclude omnimind-py` (comando do CI), mantendo a
  armadilha do `cargo test` cru; acrescentar `--features system-blas` e o pytest
  PyO3; atualizar a data/commit do status.
- §9: remover/rotular "Ambiente já preparado nesta VM" — é o estado do autor, não
  um pré-requisito do novato.
- §14: incluir a linha do doctor com `OMNIMIND_RUN_ROOT` explícita e explicar
  `shadow degraded` como fallback (ver §4.2.3).
- Nova seção "Backup/restore e saúde" (HF/GDrive, include-parquet, guardas).

#### 4.1.3 llama.cpp + patch (opcional, upstream :8098)

```bash
# Pré: CUDA toolkit com nvcc; GPU: 89 (Ada/L4), 90 (Hopper), 120 (Blackwell).
git clone https://github.com/ggml-org/llama.cpp /content/llama.cpp
cd /content/llama.cpp
# O commitado não tem nemotron_h_block_out-; o trabalho está corrompido em 147.
# Use o diff válido, gerado no tree COM as duas edições (não checkout depois):
#   git diff common/common.cpp > /tmp/full.patch
git apply --check /tmp/full.patch || { echo "patch inválido; não continue"; exit 1; }
git apply /tmp/full.patch
grep -q nemotron_h_block_out common/common.cpp || { echo "hook faltando"; exit 1; }
cmake -B build -G Ninja -DCMAKE_BUILD_TYPE=Release \
  -DGGML_CUDA=ON -DCMAKE_CUDA_ARCHITECTURES=${OMNI_CUDA_ARCH:-89} \
  -DCMAKE_CUDA_COMPILER=/usr/local/cuda/bin/nvcc
cmake --build build --target llama-server -j"$(nproc)"
build/bin/llama-server --version
```
# O script do repo (build_llama_cb_eval.sh) clona main, aplica o patch só se o
# tree estiver limpo, default arch 89, e não roda smoke nem checa o hook; use o
# bloco acima como referência e valide o mps.bin depois do primeiro token.

### 4.2 `DEPLOYMENT.md` (English) — new sections

#### llama.cpp + patch (optional, for the :8098 upstream)

```bash
# Pre: CUDA toolkit with nvcc; GPU: 89 (Ada/L4), 90 (Hopper), 120 (Blackwell).
git clone https://github.com/ggml-org/llama.cpp /content/llama.cpp
cd /content/llama.cpp
# The committed patch has no nemotron_h_block_out-; the working one is corrupt
# ("corrupt patch at line 147"). Use the valid diff, generated in the tree WITH
# both edits (do not checkout afterwards):
#   git diff common/common.cpp > /tmp/full.patch
git apply --check /tmp/full.patch || { echo "invalid patch; aborting"; exit 1; }
git apply /tmp/full.patch
grep -q nemotron_h_block_out common/common.cpp || { echo "hook missing"; exit 1; }
cmake -B build -G Ninja -DCMAKE_BUILD_TYPE=Release \
  -DGGML_CUDA=ON -DCMAKE_CUDA_ARCHITECTURES=${OMNI_CUDA_ARCH:-89} \
  -DCMAKE_CUDA_COMPILER=/usr/local/cuda/bin/nvcc
cmake --build build --target llama-server -j"$(nproc)"
build/bin/llama-server --version
```
# The repo script (build_llama_cb_eval.sh) clones main, applies the patch only on
# a clean tree, defaults arch 89, and runs no smoke check or hook check; use the
# block above as the reference and validate mps.bin after the first token.

#### Zero-to-running on a VM (recommended path)

```
# System packages (Ubuntu/Debian/Colab)
sudo apt-get update
sudo apt-get install -y build-essential pkg-config libssl-dev clang lld \
  cmake ninja-build git curl uv python3.12 python3.12-venv python3-dev
# Optional GPU: install CUDA toolkit; verify nvcc --version

# Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
source "$HOME/.cargo/env" && rustup default stable

# Code and tests (same command as CI; bare `cargo test` fails to link omnimind-py)
git clone https://github.com/fahbrain-omnimind/omnimind-native
cd omnimind-native
export PYO3_USE_ABI3_FORWARD_COMPATIBILITY=1
cargo test --workspace --exclude omnimind-py
cargo build --release

# Python system venv (script targets /usr/bin/python3.12)
bash scripts/omnimind_python_env.sh
/content/venvs/omnimind/bin/python -c \
  "import fastapi, uvicorn, duckdb, pyarrow, huggingface_hub; print('venv ok')"

# Run (assumes llama-server on :8098 if used; build it first with the
# patched llama.cpp in 4.2.1 and pass OMNI_SERVER_MPS_BIN in its environment)
export OMNIMIND_RUN_ROOT="$PWD/data/run"
export OMNI_SERVER_MPS_BIN=/tmp/omnimind/erika27b/mps.bin
export OMNI_SERVER_STEER_BIN="$PWD/runtime_config/steer_state.bin"
mkdir -p runtime_config/kernel_ternary /tmp/omnimind/erika27b
bash scripts/start_standalone_stack.sh

# Health: HTTP + per-service + the observer twin
curl -fsS http://127.0.0.1:8081/health
OMNIMIND_RUN_ROOT="$PWD/data/run" \
  /content/venvs/omnimind/bin/python scripts/omnimind_runtime_doctor.py \
  --run-root "$PWD/data/run" --interval 3
pgrep -af 'omnimind-.*-service|omnimind-gemelo-daemon'
tail -n 50 /tmp/omnimind/logs/gemelo.log
```

Expected: `/health` 200 with `"status":"ok"`; doctor 13 `operational` and
`shadow` degraded **only because the primary snapshot is absent** (observer
fallback) — check `shadow_ticks.reason`; gemelo log should show no repeated
`write ... No such file or directory` after the directory exists. The doctor is
timing-sensitive: with `--interval 0` the same tree can show 13 `operational` +
1 `failed` (workspace: cycles 761→761, DB growth 0, `frame_cycle DB=761 !=
frame=762`) and exit 1. Run it 2–3× and do not treat a single exit as the
health verdict.

#### Restore from the private Hugging Face repo (with guardrails)

```
export OMNIMIND_HF_BACKUP_REPO=<seu-usuario-hf>/omnimind-native-runtime-backups
export HF_TOKEN=...                       # write access; never commit; file 0600
/content/venvs/omnimind/bin/python scripts/omnimind_hf_backup.py --list

# NOTE: the current --restore has --dry-run/--force and runs integrity_check on
# the extracted SQLite files, but it deletes its own .pre-restore-* and has no
# machine_id/_RESTORE_REPORT/parquet metadata check. Stop writers, move the live
# root outside the target (the script will not delete a target that does not
# exist), then restore:
pgrep -af 'omnimind-.*-service|omnimind-gemelo-daemon' && echo "stop services"
mv data/run "data/run.pre-hf-restore.$(date -u +%Y%m%dT%H%M%SZ)"
/content/venvs/omnimind/bin/python scripts/omnimind_hf_backup.py --restore \
  --stamp 20261223T130128Z

# Verify: mesh/state.sqlite exists and every SQLite passes integrity_check;
# the newest backup has include_parquet=false (no 464D lake). The current backup
# code defaults to include_parquet=true, but existing backups were made with
# false; check the manifest before expecting the lake.
/content/venvs/omnimind/bin/python - <<'PY'
import sqlite3, pathlib, sys
bad = []
for p in pathlib.Path('data/run').rglob('*.sqlite'):
    con = sqlite3.connect(f'file:{p}?mode=ro', uri=True)
    if con.execute('PRAGMA integrity_check').fetchone()[0] != 'ok':
        bad.append(str(p))
print('sqlite failures:', bad or 'none')
sys.exit(1 if bad else 0)
PY
```

Remaining gaps to implement (not a from-scratch proposal): do not delete
`.pre-restore-*`, write `_RESTORE_REPORT.json` (stem, SHA, sqlite_verified,
parquet, timings), check `machine_id`/host with `--allow-foreign-machine`, check
Parquet metadata, and make `--dry-run` print `include_parquet`/counts/target.
Reuse `omnimind_backup_restore.py`'s contract instead of `rmtree`/`copytree`.
A full restore of the 1.24 GB tar / 1.7 GB mesh DB took >9 min in this audit
(stopped at ~1.1 GB staging at 560 s); budget disk and time.

#### Service health, including shadow/observer fallback

Explain in the guide, not just in the output:

- `omnimind-shadow-service` runs `observer_only` when the primary snapshot is
  absent. `status=degraded` is then expected: `shadow_ticks.reason` says the
  primary is missing and the twin operates as observer fallback. It still
  publishes the OMNIHOT1/NSH frame and writes Parquet.
- `omnimind-gemelo-daemon --mode observer` is a separate process. Check its PID,
  `/tmp/omnimind/logs/gemelo.log`, and
  `data/monitor/sovereign_gemelo_runtime.sqlite`; the doctor currently does not
  cover it.
- Missing `/proc/omnimind` in a container is not degradation (native `/proc`
  mode); real kernel-space needs QEMU/real hardware.
- A missing `runtime_config/kernel_ternary/` makes the gemelo log repeated write
  errors; create it or correct the path.

#### Troubleshooting additions

| Symptom | Check | Fix |
|---|---|---|
| `cargo: command not found` after rustup | `source "$HOME/.cargo/env"` / `echo $PATH` | source in the same shell; rustup installer does not change the current shell |
| `uv: command not found` | `which uv` | install uv (the installer assumes it) |
| `nvcc: not found` / CUDA build fails | `nvcc --version`, GPU arch | install CUDA toolkit; set `OMNI_CUDA_ARCH` for the GPU (89 Ada/L4, 90 Hopper, 120 Blackwell) or build CPU |
| `git apply` fails / server has no cb_eval | `git diff -- common/common.cpp`, `git apply --check` | use a clean worktree/pinned commit; do not build with a dirty tree |
| HF 401/403 | `hf auth whoami -q`, repo exists/private, token scope | `hf auth login` or `HF_TOKEN` 0600 with write access |
| GDrive backup root missing | `ls` the mount/path | mount/permissions, or use `--local-root`; boot restore exits 2 |
| restore done but runtime empty | `echo $OMNIMIND_RUN_ROOT`; `ls data/run/*/state.sqlite` | align roots; restore into the same root services use |
| 14 services "started" but logs error | `pgrep -af`, `/tmp/omnimind/logs/*.log`, doctor | missing binaries/dirs; launcher should exit non-zero (proposed) |
| `shadow degraded` | `shadow_ticks.reason` | if reason is "primary absent", it is observer fallback, not a fault |
| gemelo log write errors | `ls runtime_config/kernel_ternary` | create dir or fix `--kernel-ternary-write/read` |
| `/proc/omnimind` missing | `docs/design/VM_REALITY_QEMU.md` | expected in container/VM; not a degradation |

---

## 5. Acceptance checklist for a novice (from clean clone)

Mark each; stop and fix on first failure.

1. `cargo --version` e `rustc --version` ≥ a versão do CI (stable).
2. `cargo test --workspace --exclude omnimind-py` → exit 0 (executado aqui;
   alguns crates com 0 testes). `cargo test --workspace` (com omnimind-py) falha
   no link com `undefined symbol: PyErr_WriteUnraisable` — é a armadilha esperada.
3. `cargo build --release` → exit 0; 16 bins `omnimind-*-service` (incl.
   `kernel-engines-service`) + `omnimind-gemelo-daemon` +
   `libomnimind_native.so`. O launcher espera 14 dos 16.
4. `/content/venvs/omnimind/bin/python -V` (3.13.18) e imports
   (fastapi/uvicorn/duckdb/pyarrow/huggingface_hub) OK. O venv não tem pip; use
   `uv pip`.
5. `/content/venvs/pyphi/bin/python -c "import pyphi; print(pyphi.__version__)"`
   OK (2.0.0rc5.dev74) se usar IIT; ele não tem pyarrow/hub.
6. `bash scripts/start_standalone_stack.sh` → exit 0 **e** `/health` 200; o
   launcher cria `runtime_config/kernel_ternary` (proposto; hoje não).
7. `pgrep -af` mostra 14 services + gemelo; nenhum bin faltante; o gemelo log
   sem `failed: write ... No such file or directory` após o diretório existir.
8. Doctor com `--run-root data/run`: 13 operational + shadow `degraded` (ou
   workspace `failed`/exit 1 se o probe caiu entre ciclo/DB/frame — o resultado
   é instável; rode 2–3× e leia o motivo). Sem `--run-root` é falso negativo
   (14 absent) — não use o default.
9. `omnimind_hf_backup.py --list` mostra ≥1 backup; o manifesto do backup mais
   novo tem `include_parquet=false` (o código atual default true, mas os
   existentes são false).
10. Restore de teste em uma cópia do run root (nunca em produção): pare serviços,
    mova o run vivo para fora do alvo, `--restore`, SQLite `integrity_check` ok e
    `mesh/state.sqlite` presente. Budget >9 min e staging ~1,1 GB; a tentativa
    aqui parou em 560 s nessa cópia.
11. PyO3: `maturin build --release --interpreter /content/venvs/omnimind/bin/python`
    gera wheel cp313; instale com `uv pip` (não `pip`, que não existe no venv).
    Se o wheel for cp314, o build não usou o interpretador certo.
12. Se usar Nemotron: o patch commitado não tem o hook e o de trabalho está
    corrompido; regenerar/commitar e validar `git apply --check` antes de confiar
    em `mps.bin` 52×2688 / update por token. Sem isso, F10/P0.

---

## 6. Limitações deste audit

- Executado: `cargo test --workspace --exclude omnimind-py` (exit 0),
  `cargo test --workspace` (exit 101 no link), `cargo build --release` (exit 0;
  16 bins + gemelo), `git apply --check` do patch commitado (aplica, sem
  Nemotron) e da versão de trabalho (corrompida em linha 147), `git diff`
  completo (aplica), doctor com/sem `--run-root` (interval 1 e 0; resultados
  diferentes) e `omnimind_hf_backup.py --list`/manifesto, mais uma tentativa de
  restore com `--force` para alvo temporário.
- O restore HF não concluiu: parou em ~1,1 GB de staging em 560 s (tar de 1,24 GB,
  `mesh/state.sqlite` de 1,7 GB); não validei a troca final nem um restore
  completo.
- O doctor não tem um baseline único: com `--interval 1` o tree deu 13
  `operational` + shadow `degraded`/exit 2; com `--interval 0`, 13
  `operational` + 1 `failed` (workspace timing: cycles 761→761, DB growth 0,
  `frame_cycle DB=761 != frame=762`)/exit 1. Ambos são observações válidas de
  janelas diferentes; não validei um único resultado como "o" estado.
- Não validei o build CUDA do llama.cpp nem a captura `mps.bin`; o build manual em
  `/content/llama.cpp` com o diff completo funcionou (`llama-server` ligado), mas
  o script do repo usa o patch corrompido/sem Nemotron. Não testei em VM limpa nem
  máquina real.
- O audit é da árvore de trabalho (7 modificados, 6 untracked mais o diretório
  temporário `docs/reports_runtime/audits_20261221_22/_mesh_probe_tmp/` de probe
  IIT4), não de um clone limpo; `omnimind_hf_backup.py`, `.mcp.json`, `AGENTS.md`
  e este relatório são untracked e são parte dos achados. `scripts/omnimind_hf_backup.py` e
  `patches/llama_cb_eval.patch` mudaram durante a auditoria (13:23); o relatório
  reflete o estado em 13:40.
- `/content/load_secrets.sh` não foi lido (segredo); só se verificou permissão
  (0600). Não acessei valores de token.
- Razões de "degraded" do shadow foram lidas de `metrics.json`/SQLite read-only;
  não alterei serviços.

---

## Apêndice A — Inventário rápido dos arquivos lidos e status git

| Arquivo | Status | Observação |
|---|---|---|
| `COMECE_AQUI.md` | tracked | docs de onboarding; §3/§9/§14 desatualizados |
| `README.md` | tracked | venvs/backup inconsistentes |
| `DEPLOYMENT.md` | tracked | Mode 1/2 com caminhos/binários inexistentes |
| `AGENTS.md` | **untracked** | canônico para agentes, mas não vai para clone |
| `.mcp.json` | **untracked** | MCP servers absolutos, sem HF_TOKEN |
| `scripts/start_standalone_stack.sh` | modificado (trabalho) | launcher sem guards/saúde/source de env |
| `scripts/omnimind_python_env.sh` | tracked | 3.12 fixo, `uv` implícito |
| `scripts/omnimind_boot_restore.sh` | tracked | só GDrive/local, root default |
| `scripts/omnimind_hf_backup.py` | **untracked** | guarda/dry-run/integridade, mas apaga pré-restore, sem machine_id/_RESTORE_REPORT; 18.368 B em 13:23 |
| `patches/llama_cb_eval.patch` | tracked + modificado | commitado sem Nemotron; trabalho corrompido em linha 147 |
| `/content/omnimind_env.sh` | fora do repo | não é foncado por launcher/units |
| `scripts/omnimind_install.sh` | tracked | installer real, não documentado |
| `scripts/omnimind_runtime_doctor.py` | tracked | default/run root/sem gemelo |
| `config/backup_supervisor.runtime.json` | **ausente** | só `.example.json` (caminhos/placeholder) |
| `requirements-iit4.txt` | tracked | pyphi 2.0/Python ≥3.13 |
| `requirements-quantum.txt` | tracked | provavelmente legado (3.11/pyphi 1.2) |

## Apêndice B — Comandos de verificação usados

```bash
git ls-files scripts/omnimind_hf_backup.py .mcp.json AGENTS.md
git log --oneline -- scripts/omnimind_hf_backup.py
git status --short

# patch: commitado aplica, sem Nemotron; trabalho está corrompido
git show HEAD:patches/llama_cb_eval.patch | grep -c nemotron   # 0
git apply --check patches/llama_cb_eval.patch                   # corrupt line 147
git -C /tmp/llama-clean apply --check <(git show HEAD:patches/llama_cb_eval.patch)  # COMMITTED_APPLIES
git diff > /tmp/full.patch
git -C /tmp/llama-clean apply --check /tmp/full.patch           # COMBINED_APPLIES

# testes/build (cargo 1.100.1)
cargo test --workspace --exclude omnimind-py    # exit 0
cargo test --workspace                          # exit 101 (link Py)
cargo build --release                           # exit 0; 16 bins + gemelo

# PyO3: sem --interpreter gera cp314; com o venv 3.13 gera cp313
cd crates/omnimind-py
maturin build --release                          # wheel cp314 (não usar)
maturin build --release --interpreter /content/venvs/omnimind/bin/python

# HF: lista/manifesto (read-only) e restore tentado com --force em alvo temporário
/content/venvs/omnimind/bin/python scripts/omnimind_hf_backup.py --list
#   2 backups ~1.24 GB; mais novo include_parquet=False, 426 arquivos, 24 SQLite ok
/content/venvs/omnimind/bin/python scripts/omnimind_hf_backup.py --restore \
  --force --stamp 20261223T130128Z \
  --run-root /tmp/omnimind/hf-restore-test/run \
  --monitor-dir /tmp/omnimind/hf-restore-test/monitor
#   → timeout 560 s em ~1.1 GB de staging (tar 1.24 GB; mesh 1.7 GB)

# doctor: default (falso negativo) vs --run-root
/content/venvs/omnimind/bin/python scripts/omnimind_runtime_doctor.py --interval 1
/content/venvs/omnimind/bin/python scripts/omnimind_runtime_doctor.py \
  --run-root data/run --interval 1
#   default: 14 absent/degraded/exit 2
#   --run-root --interval 1: 13 operational + shadow degraded/exit 2
#   --run-root --interval 0: 13 operational + 1 failed (workspace timing)/exit 1

tr '\0' '\n' < /proc/<erika_pid>/environ | grep -E 'OMNI_SERVER|OMNIMIND_COUPLE'
tail -n 50 /tmp/omnimind/logs/gemelo.log
# shadow:
/content/venvs/omnimind/bin/python - <<'PY'
import sqlite3
c=sqlite3.connect('file:/content/omnimind-native/data/run/shadow/state.sqlite?mode=ro', uri=True)
print(c.execute("select mode,last_status,reason from service_state").fetchone())
print(c.execute("select cycle,status,mode,reason from shadow_ticks order by cycle desc limit 1").fetchone())
PY
```

---

Fim do relatório. Próximos passos sugeridos: aplicar **P0** (regenerar/commitar o
patch do llama.cpp com o hook Nemotron e validar em worktree limpo), depois P1
(versionamento do script HF/.mcp/AGENTS e installer como caminho oficial), P3/P4
(restore com pré-restore preservado, report/machine_id e aviso de parquet),
P5/P6 (launcher/hook/smoke), P2/P10 (diagnóstico) e P7–P9/P11/P12 (docs e
homologação).
