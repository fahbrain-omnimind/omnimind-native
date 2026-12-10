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
- `/tmp/data`: backup privado — tarballs Kilombo, exports Parquet/JSON,
  legado/artefatos agente, archives.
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
- Backup: manifesto + sha256, verificação de restore, Drive/HF privado;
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
- Hipergrafo público gerado: 60 repos HF, 16.876 arquivos, 16.936 nodes,
  16.876 edges, 0 findings de sanitização; JSON+Parquet em
  `/tmp/omnimind/avmm/hypergraph-public.*` e backup em `/tmp/data/avmm/`
  (sha256: JSON `dbd5b83f6f70bce756901256680f30dfa2cfd0482a74f6e76bd8f8efe75db03e`,
  Parquet `60207d46f78d233ccb944b267539343888e6eb7a4b8cd4bd353aedc3208a8ab4`,
  edges `91a6d30f14efb4cb527124212aeea120a377d6b893b842628f1c4483669b4e90`).
  Publicado em `fabricioslv/omnimind-avmm-hypergraph-public` (dataset, 8
  arquivos, hashes conferem). Scaffold privado `fabricioslv/omnimind-avmm-private`
  (5 arquivos: README/POLICY/SCHEMA/manifest, sem dados, aguardando aprovação).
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