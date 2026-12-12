# Backup privado automático (supervisor de 30 minutos)

Data: 2026-12-10. Escopo: relatórios internos, bancos SQLite/Parquet/NPZ do
sistema, configuração de runtime e ativações Erika. O código-fonte dos repos
continua no Git (clone de novo quando necessário); este supervisor não copia
repos inteiros nem modelos grandes por padrão.

O Google Drive usado é o privado montado em `/content/drive/MyDrive` (VM).
O supervisor escreve em
`/content/drive/MyDrive/omnimind_native_backups` e, se o mount não estiver
disponível/escrevível, mantém uma cópia local e sai com código 1 (não trata
como sucesso remoto).

## O que é copiado

Configure em `config/backup_supervisor.local.json` (0600, fora do Git; o
exemplo comente/ajuste em `config/backup_supervisor.example.json`):

- `runtime_*` (obrigatórias, ver `docs/BACKUP_RUNTIME_DBS.md`):
  `/tmp/omnimind/run/{integration-loop,workspace,kernel-core,mesh}` inteiros —
  `state.sqlite` de cada serviço, `federation/dodecatiad_live.{json,jsonl,sqlite}`,
  lakes Parquet (`federation/parquet/...` e `mesh/parquet/...`) e
  `metrics.json`. São capturados com SQLite backup API (WAL dobrado no
  snapshot; `-wal`/`-shm` nunca vão para o backup) e com `restore_path` no
  manifesto, o que permite restaurar no layout de runtime.
- `native_dbs`: `/content/omnimind-native/data/monitor/*.sqlite` (bancos
  principais; snapshot consistente via SQLite backup API, não cópia de
  arquivo durante escrita).
- `erika_live_dbs`: `/tmp/omnimind/erika_live/**/*.sqlite`.
- `reports`: `/tmp/omnimind/audits`, `/tmp/omnimind/erika_review/reviews` e
  `summary.md` do audit Sonar.
- `steer_state`: `runtime_config/steer_state.json` (se existir; é opcional no
  exemplo).
- `activations`: `/tmp/omnimind/erika27b/vectors` (NPZ).
- `inventory_roots`: diretórios onde novos bancos/relatórios devem ser
  detectados automaticamente. No config de runtime o valor é `[]`: a
  descoberta implícita foi desligada para não varrer `/tmp/omnimind` nem
  `/content/drive` em loop; a cobertura é declarada nas `sources`. Se um
  arquivo não salvo aparecer numa `inventory_root`, ele entra como candidato e,
  com `auto_include_candidates: true`, é incluído na próxima execução.

Padrões de exclusão: `.git`, `target`, `node_modules`, `__pycache__`, `.venv`,
`*.log`, nomes com `token`/`secret`, `*.key`/`*.pem`, arquivos temporários.
`max_file_bytes` (padrão 256 MiB) falha o run se um arquivo configurado for
maior (não pula silenciosamente).

## Sanitização antes de sair da máquina

A ordem é: ler/validar -> sanitizar -> escrever em staging privado ->
manifesto/hashes -> upload -> verificação -> marca de restauração.

- Texto/JSON/MD/CSV: tokens HF/GitHub/GitLab/AWS/Google/OpenAI, chaves
  privadas, IPv4/IPv6, caminhos internos (`/tmp`, `/content`, `/home`,
  `/root`) e PIDs quando fornecidos.
- SQLite: snapshot com `sqlite3` backup API; colunas TEXT/CHAR/CLOB são
  redesctas linha a linha; a verificação reprova se restar qualquer
  sensível. BLOB continua sendo escaneado no arquivo final; se encontrar
  sensível e `allow_unredacted_binary` for false, o run falha.
- Parquet: colunas string redigidas e verificadas.
- NPZ: arrays `U`/`S` são redigidos no mesmo dtype/comprimento
  (placeholders não truncam segredos) e arrays numéricos são copiados;
  object arrays ou membros não-`.npy` com sensível falham para revisão
  manual. Binários não-NPZ são escaneados em UTF-8/16/32 (com offsets) e
  sensíveis não redigidos são rejeitados. O modo
  `--allow-unredacted-binary` existe apenas para override explícito e marca
  `copied_binary_unredacted` + warning no manifesto/relatório.
- O manifesto e os relatórios não incluem caminhos absolutos de origem
  (usam caminhos relativos e `root_id` hash); caminhos absolutos que
  persistirem são redigidos antes de gravar.

Nenhum dado é enviado para HF/GDrive público. O Drive alvo é privado e o
supervisor não escreve em repos públicos.

## Integridade, retenção e falhas

- Cada run tem `manifest.json` (SHA-256 por arquivo), `_RESTORATION_POINT.json`
  e `data/`. O run só fica `valid` depois do upload e da verificação
  byte-a-byte no GDrive; antes disso é `building`/`local_only`.
- Retenção: mantém os 2 mais recentes válidos em local e remoto.
  Runs inválidos/`local_only` não são contados nem apagados automaticamente;
  fiquem para análise/recovery. Nunca se apaga o run atual.
- Lock (`fcntl`) evita execuções simultâneas; o segundo processo sai com 3.
- Se o GDrive não estiver disponível/privado: o run local é mantido,
  `_RESTORATION_POINT.json` fica `local_only`, o relatório `*-LOCAL_ONLY.json`
  registra o erro e o exit code é 1.
- Fonte obrigatória ausente: exit 1, relatório `*-FAILED.json`, nenhum upload.
  `--allow-missing-sources` registra a ausência e continua (use conscientemente).
- Binário sensível sem override: exit 1, sem upload, relatório de falha.
- Diretórios de saída devem ser privados (0700) e owned pelo usuário; files
  0600. O supervisor falha se o local/GDrive não for privado.

## Instalação (systemd)

Escolha **um** dos dois modos:

1. Serviço em loop (simples, roda a cada 1800s):
   ```bash
   sudo cp deploy/systemd/omnimind-backup-supervisor.service /etc/systemd/system/
   sudo systemctl daemon-reload
   sudo systemctl enable --now omnimind-backup-supervisor.service
   systemctl status omnimind-backup-supervisor.service
   journalctl -u omnimind-backup-supervisor.service -f
   ```
2. Timer + oneshot (alternativa; não combine com o loop para evitar trabalho
   duplicado, embora o lock impeça sobreposição):
   ```bash
   sudo cp deploy/systemd/omnimind-backup-supervisor{,-once}.service \
     deploy/systemd/omnimind-backup-supervisor.timer /etc/systemd/system/
   sudo systemctl daemon-reload
   sudo systemctl enable --now omnimind-backup-supervisor.timer
   systemctl list-timers omnimind-backup-supervisor.timer
   ```

O config local é
`/content/omnimind-native/config/backup_supervisor.local.json` (0600). Ajuste
caminhos/DB privados por usuário ali, não no exemplo versionado. O serviço roda
como root (igual aos outros units do projeto); se usar outro usuário, ele precisa
ser dono/direito de leitura dos sources e escrita no local/GDrive.

Testes manuais:

```bash
cd /content/omnimind-native
python3 scripts/omnimind_backup_supervisor.py --dry-run \
  --config config/backup_supervisor.local.json
python3 scripts/omnimind_backup_supervisor.py --inventory \
  --config config/backup_supervisor.local.json
python3 scripts/omnimind_backup_supervisor.py --once \
  --config config/backup_supervisor.local.json
```

Exit codes: 0 ok/inventory/dry-run; 1 falha de validação/upload/sensível/fonte
obrigatória; 2 erro de configuração/infraestrutura; 3 lock em uso.

## Restauração

O fluxo completo de restore de runtime (layout `restore_path`, integridade
SQLite/Parquet, boot e VM × máquina real) está em
`docs/BACKUP_RUNTIME_DBS.md`. Resumo:

```bash
python3 scripts/omnimind_backup_restore.py --list \
  --local-root /tmp/omnimind/omnimind_backups \
  --gdrive-root /content/drive/MyDrive/omnimind_native_backups

# verifica o run válido mais novo (GDrive primeiro) sem escrever
python3 scripts/omnimind_backup_restore.py --latest --source gdrive --dry-run \
  --gdrive-root /content/drive/MyDrive/omnimind_native_backups/runtime

# restore para um target vazio/privado 0700 (ninguém está escrevendo lá)
python3 scripts/omnimind_backup_restore.py --latest --source gdrive \
  --gdrive-root /content/drive/MyDrive/omnimind_native_backups/runtime \
  --target /tmp/omnimind/restore-<RUN_ID>

# boot da VM: restaura o último run válido em /tmp/omnimind/run (ou pula se há dado vivo)
./scripts/omnimind_boot_restore.sh --dry-run
./scripts/omnimind_boot_restore.sh
```

O restore verifica o status `valid`, o hash do manifesto, o hash de cada arquivo,
a segurança de cada `restore_path`, ausência de symlinks e ausência de arquivos
não listados. Só então copia para um staging privado e move para o target. O
target precisa existir vazio/privado 0700 ou não existir (pai existente); não
sobrescreve. Depois do move, roda `PRAGMA integrity_check` em cada SQLite e lê
os metadados de cada Parquet; falha de integridade aborta o restore. O relatório
`_RESTORE_REPORT.json` é escrito dentro do target. Para restaurar sobre o
sistema em operação: pare o daemon/servidor, restaure para um diretório novo,
valide e troque o caminho de dados por symlink/rename, iniciando depois. Guarde
o dado antigo até validar.

## HF token (autônomo, sem vazamento)

`knowledge/hf_auth.py` resolve `HF_TOKEN`/`HUGGING_FACE_HUB_TOKEN` ou um token
de cache `~/.cache/huggingface/token` / `~/.huggingface/token` somente se for
arquivo regular, owned pelo usuário, não symlink e 0600. `knowledge/hf.py` usa
isso automaticamente. `scripts/hf_auth.py` mostra a origem e valida com um
whoami read-only (redirecionamentos desabilitados) sem imprimir o token:

```bash
python3 scripts/hf_auth.py
python3 scripts/hf_auth.py --check
```

O token fica só em memória/ambiente; não é escrito em manifestos, logs ou
respostas MCP. O MCP público do hipergrafo continua sem token (dados públicos);
o acesso a datasets privados usa o helper no fluxo de conhecimento.

## Testes

- `tests/test_omnimind_backup_supervisor.py`: sanitização, snapshot SQLite,
  redaction de strings em NPZ (numérico preservado), candidato automático,
  retenção 2, falha fechada, lock, dry-run, no-upload, upload failure ->
  local_only, binário sensível.
- `tests/test_omnimind_backup_restore.py`: restore verificado, tamper, target
  ocupado, marcador inválido, restore remoto/`--list`.
- `tests/test_omnimind_backup_runtime_dbs.py`: DB vivo com WAL, layout
  `tree_root`/`restore_path`, lakes Parquet, restore com SHA+integridade,
  `restore_path` inseguro, boot restore (skip live/restore/replace), pyarrow
  ausente e parse dos configs de runtime.
- `tests/test_hf_auth_hermetic.py`: env/cache, permissão 0600, symlink, sem
  vazamento no CLI.
- `tests/test_path_safety_hermetic.py` (quando presente): path traversal,
  symlink, dirs privados, writes atômicos.
- `tests/test_hermetic_modules_squad.py`: suíte hermética extra dos módulos
  (sem torch/prod DB/rede).

Rode: `python3 -m pytest -q`.

## Limitações / cuidados

- Sanitização é baseada em padrões; valores em formatos/encoding não
  reconhecidos ou cifrados podem escapar. Para dados muito sensíveis, mantenha
  o Drive criptografado/privado e evite `--allow-unredacted-binary`.
- O Drive é uma cópia em nuvem privada; a política AVMM continua valendo
  (sem público, com revisão). Não use este supervisor para publicar.
- Repos/fonte não são backup aqui; use Git remoto. Modelos grandes não são
  copiados por padrão (e `max_file_bytes` falha se exceder).
- O mount do Drive deve estar disponível no boot; se for uma unidade FUSE/
  rclone, garanta que sobe antes do serviço (ou use o timer com
  `After=`/`Requires=` apropriado). Se falhar, o run fica `local_only` e o
  exit code indica o problema.