# AVMM: política de dados, hipergrafo e caminhos

Data: 2026-12-10. Escopo: módulos centrais, bancos de ciclos, logs/auditorias,
hipergrafo de repos e uploads públicos/privados.

## 1. Princípios

- Preservar módulos centrais, bancos de ciclos, metadados de auditoria e
  continuidade entre VMs.
- Podar dados efêmeros/derivados e payloads brutos; nunca apagar central sem
  backup verificado.
- Registrar que algo executou (metadados redigidos: hora, ato, hashes,
  resultado), não necessariamente o payload bruto. A política default é
  "preservar metadados, não persistir conteúdo sensível executado".
- Tudo que for para HF privado/Drive passa por sanitização (tokens, PIDs,
  caminhos internos, IPs) e revisão antes do upload.
- Hipergrafo público só com repos/contents públicos (e local relativo), sem
  segredos/caminhos absolutos; fase privada depois.
- Não portar cegamente do i5: comparar com revisão/VCS, preservar aspectos
  técnicos e a posição filosófica do sistema; capacidades/integrações/
  formulações são revisadas por instalação/VM/protocolo nativo.

## 2. Caminhos padronizados

- `/tmp/omnimind`: runtime — control plane, Erika 27B (`RUN_DIR`), shim
  ternário simulado, auditorias, revisor Erika, extracts/validações.
- `/tmp/data`: backup privado (tarballs Kilombo, exports Parquet/JSON,
  legado/artefatos agente, archives) e também áreas públicas verificadas
  (`hg-public`, `corpus-redacted`). `hg-private`/`hg-private-redacted`
  permanecem privados e não são publicados.
- `/content/...` (ou caminhos do sistema): repos/fontes centrais; não podar.
- `/tmp/opencode`: apenas scratch do agente/harness, não padrão de sistema.
  O que era persistente foi migrado para `/tmp/omnimind` e `/tmp/data`
  (reviewer, auditorias, control plane, 27B, erika_live, extracts, tarball
  Kilombo). Permissões `0700`/`0750`; backups em `.gitignore`/private.
- O control plane, o 27B, o revisor e o loop de auditoria foram reiniciados
  nos novos caminhos e validados (audit 15 OK / 1 WARN ALSA headless /
  0 FAIL).

## 3. Hipergrafo

- Nodes: repos (HF públicos models/datasets/spaces; locais git/trees/reports),
  arquivos, formatos, projetos/tags.
- Edges: `contains`, `related`, `derived_from`, `reviewed`, `sanitized`,
  `exported_to`.
- Público primeiro (padrão do ferramenta): somente HF público
  (`--include-private` desligado). `--include-local` é opt-in e só com
  sanitização/revisão (fase privada/full); sem isso, o hipergrafo local não
  é gerado. Metadados incluem formato/tamanho/hash (arquivos pequenos), sem
  caminhos absolutos locais/secrets. Fase privada depois, com repo privado e
  aprovação.
- Ferramentas: `scripts/avmm_hypergraph.py`,
  `scripts/sanitize_for_upload.py`, `scripts/sqlite_to_parquet_json.py`.
- Repos HF: público `fabricioslv/omnimind-avmm-hypergraph-public` e privado
  `fabricioslv/omnimind-avmm-private` (README/política/schema; sem dados
  sensíveis até aprovação).
- Cada node carrega procedência, status de revisão e sanitização; não é cópia
  cega.

## 4. Classificação, preservação e poda

| Categoria | Ação |
|---|---|
| Módulos centrais / código | Preservar; backup; não podar sem aprovação |
| Bancos de ciclos | Preservar; exportar Parquet/JSON; backup privado |
| Metadados de auditoria (hashes/contagens/registros redigidos) | Preservar |
| Logs com payloads/brutos | Podar por retenção; não usar para treino sem sanitização |
| Caches/temp/extractions | Podar; reconstruível |
| Archives/backups | Preservar em `/tmp/data`/Drive/HF privado |
| Derivados/vetores | Preservar se forem produto; senão podar |

- Daemon: podar efêmeros/derivados por política allow/deny, com dry-run e
  backup; preservar central e metadados. Registro de ação redigido; não salvar
  payload sensível executado. Integração no daemon Rust continua pendente;
  este documento é a política e o helper dry-run é o próximo passo.
- Backup automático de 30 min: `scripts/omnimind_backup_supervisor.py` (sanitização, snapshot SQLite, manifesto/hashes, GDrive privado, retenção 2, fallback local_only) e `scripts/omnimind_backup_restore.py` (verificação antes de restaurar); ver `docs/BACKUP_SUPERVISOR.md`. Backup: manifesto + sha256, verificação de restore, Drive/HF privado;
  central sempre com backup antes de qualquer poda/migração.

## 5. Sanitização

- Padrões: tokens HF/GitHub/GitLab/AWS/Google/OpenAI, chaves privadas,
  IPv4/IPv6, caminhos internos (`/content`, `/tmp/omnimind`, `/tmp/data`,
  `/tmp/opencode`, `/home/...`), PIDs (lista opcional), possíveis e-mails.
- Texto/JSON e colunas string de Parquet; cópias redigidas; relatório com
  arquivo/linha/offset/tipo; saída 2 em findings arriscados sem
  `--allow-risky` (que exige revisão explícita).
- Gate de upload: rodar sanitizer, revisar relatório, então enviar. O
  hipergrafo público é metadado; o repo privado recebe dados só após aprovação.
- Parquet/JSON: export read-only, manifesto/hashes; Parquet para dados/
  compressão, JSON para schema/metadados/pequenos; Postgres depois para
  dimensões vetoriais (não agora).

## 6. SQLite → Parquet/JSON → Postgres

- Export read-only (`mode=ro`), schema/rows/hashes, sanitização; começar por
  DBs pequenos/médios de ciclos (`bell_phi_v3_campaigns`,
  `wukong_qubit_history`, `hardware_characterization`), depois os grandes.
- `scripts/sqlite_to_parquet_json.py` gera `.parquet` + `.json`/manifesto e,
  com `--sanitize`, cópias redigidas. Postgres para vetores fica para a
  fase seguinte.

## 7. Validação/status

- Caminhos migrados; control plane/27B/revisor/auditoria up; audit
  15 OK / 1 WARN / 0 FAIL; fila do revisor processada (13 válidas; reviews
  em `/tmp/omnimind/erika_review/reviews/`).
- Hipergrafo público gerado: 90 repos HF (17 model/63 dataset/10 space),
  47.488 arquivos, 47.578 nodes, 47.489 edges (47.488 `contains` + 1
  `same_repo_id`), 89 IDs únicos, 1 grupo duplicado
  (`fabricioslv/gems-prize-geodawn` model+dataset), 0 erros de listagem e
  0 findings de sanitização. JSON+Parquet em `/tmp/data/avmm/hg-public/`
  (manifesto `publishable=true`, `publish_from=redacted`) com sha256:
  JSON `90bc3496f7123c1b1201dec116988736307462123798cfdc61a6deed526efd0a`,
  Parquet `d0a987ef7fae938789b4e1362f7d6060ed9340edaaca7bf5c5bc9ad073d7125b`,
  edges `509f80678fcd9e91b0c39559d6a2387862ce807355d1b39d1b728b94c2c89bcb`.
  Publicado em `fabricioslv/omnimind-avmm-hypergraph-public` (hashes conferem).
  Scaffold privado `fabricioslv/omnimind-avmm-private` (README/POLICY/SCHEMA/
  manifest, sem dados, aguardando aprovação).
- Download sandbox de corpus: 6 arquivos (2 Parquet privados do Acervo, 1 OCR
  `.txt.gz` privado, 2 manifests JSON privados, 1 `.py` público de engines).
  O sanitizador encontrou 547 findings (539 ipv4, 5 internal_path, 3 ipv6),
  todos redigidos; 3 cópias redigidas + 3 cópias limpas; re-scan das cópias
  redigidas = 0 findings. Manifesto/`SHA256SUMS` em
  `/tmp/data/avmm/corpus-manifest.json` e `corpus-SHA256SUMS` (0600); raw
  preservado em `/tmp/omnimind/avmm/downloads` (0700/0600). Nenhum upload
  público foi feito.
- MCP read-only do hipergrafo: `mcp/omnimind_hypergraph_mcp.py` (tools
  summary/search/neighbors/repo/file/check), verifica SHA-256 do manifesto,
  recusa grafos privados/locais/fora das raízes/hash divergente e reporta
  cobertura de `sha256`/`oid`/`last_modified` (o snapshot público tem hashes
  de nó vazios; isso é reportado, não disfarçado). 14 testes; docs em
  `docs/HYPERGRAPH_MCP.md`.
- Prontidão/atividades Erika: `/erika/status` (read-only), `/machine/state`
  (read-only) e `/machine/ternary?persist=false` (read-only); o default de
  `/machine/ternary` ainda persiste por compatibilidade. O script
  `scripts/audit_activity_readiness.py` / wrapper `audit_erika_activity.sh`
  reporta bancos, ids/NULL/erros/skipped, staleness, constantes/cycles,
  ativações (incl. bank live 27B vs nativa), steer e probes HTTP; saídas
  JSON/MD 0600, exit 0/1/2/3. Estado real atual: **degraded** com
  `kernel_sync_historical_errors`, `kernel_sync_seq_columns_full_null`,
  `gemelo_snapshots_stale`, `shadow_telemetry_stale` e
  `activation_bank_empty_but_live_bank_present`; warnings de
  `machine_threshold_provenance_missing`, `machine_negative_health_rows` e
  `observer_standby`. Não tratar como ready/pronto até corrigir/validar.
- Exports de ciclo: `bell_phi` (6 linhas; 16 findings, todos caminhos
  internos em `telemetry_json`/`report_path`, redigidos em `redacted/`;
  manifesto `publishable=true`, `publish_from=redacted`), `wukong` (4 linhas,
  0 findings), `hardware` (39+2+15 linhas, 0 findings). Bruto não é
  publicável quando há findings; use `redacted/`. Upload dos exports ainda
  pendente de revisão/aprovação.
- Sanitizador: IPv6 validado com `ipaddress` (não confunde timestamps
  `HH:MM:SS+00:00` nem separadores `::` de IDs), tokens/IPs/caminhos/PIDs
  redigidos; exit 0 só com cópia redigida completa, exit 2 com findings
  não redigidos (ou sem `--redact-dir`).
- Purge planner: `scripts/avmm_purge_plan.py` — dry-run por padrão; `--apply`
  exige `--retention-days` + `--backup-dir`, faz backup/hash antes de remover,
  preserva central/cycle_db/audit_metadata/backup/executed/derived/unknown e
  só candidatos de retenção são cache_tmp/log_payload (derived só com
  `--prune-derived`); 6 testes passam. Integração no daemon Rust continua
  pendente (helper de referência).
- CI/Dependabot (2026-12-10): alerts Dependabot 1–5 `fixed`; commit
  `70d734c` jobs Security Gate e Documentation & Secret Hygiene `success`;
  parity (rust-parity) em execução/reconferência; o falhamento anterior de
  `ac002c3` foi o literal de token HF fake no teste, corrigido em `70d734c`;
  SonarCloud falha também em `a1243c3` (new-code reliability/security < A),
  então é pré-existente, não regressão introduzida aqui.
- Pendente: upload dos exports de ciclo após revisão/aprovação, Postgres de
  vetores, integração de poda no daemon (helper pronto), port Python→nativo,
  calibração/benchmark 27B/262k, e reconfirmação final do parity/CI.