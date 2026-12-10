# Prontidão/atividades read-only da Erika (2026-12-10)

Objetivo: fazer a Erika aparecer, no mínimo, **auditada e com estado explícito**
(`ready`/`standby`/`no_data`/`degraded`/`error`), mostrando seus próprios
bancos atividade, dados vazios, falhas, erros e erros silenciosos — sem
escrever nos bancos, kernel ou steering. Isso é uma leitura/auditoria, não uma
declaração de correção final nem de prontidão de produção.

## Endpoints/read-only

- `GET /erika/status` — relatório de prontidão: bancos SQLite, ativações NPZ,
  steer, idades, contagens, últimos registros, NULL/distribuições, anomalias e
  flags. Não escreve.
- `GET /machine/state` — histórico da máquina (`machine_ternary_state`)
  somente leitura; não persiste linha nova.
- `GET /machine/ternary?persist=false` — compatível e read-only (última linha
  ou avaliação ao vivo sem persistir). O default `/machine/ternary` **ainda
  persiste** por compatibilidade com pollers antigos; o auditor não o chama.
- Correções na mesma rodada: import guardado de `numpy` (antes
  `/erika/affect`, `/erika/motor` e `?vectors=1` davam 500 `NameError` com
  NPZ presente), `mtime` = `stat().st_mtime`, steer corrompido explícito
  (`ok:false`, `source:"corrupt"`, `active:null`) vs ausente
  (`ok:true`, `active:false`, `source:"none"`), e `/erika/activations` com
  `empty:true` (diretório existe, sem NPZ) vs `no_data` (diretório ausente).

## Veredito e sinais

`build_status` (`server/erika_status.py`) abre SQLite com `mode=ro` +
`query_only=ON` e reporta:

- **ready**: bancos legíveis/integrais, tabelas obrigatórias presentes, sem
  erros históricos abertos, sem cobertura nula de `read_seq`/`read_writes`,
  sem staleness além dos limiares, steer válido e ativações consistentes.
- **standby**: bancos saudáveis, mas o último snapshot é `observer_standby`/
  observador (modo válido, mas não ativo).
- **no_data**: banco/ativação esperada ausente/vazia conforme o caso; a
  configuração de ativação vazia sem bank live é warning, não erro.
- **degraded**: erros históricos de kernel sync, `read_seq`/`read_writes` 100%
  NULL, staleness de gemelo/shadow/máquina, steer corrompido, bank nativa vazia
  com bank live presente, etc.
- **error**: banco ausente/ilegível ou `quick_check` != ok, schema obrigatório
  incompleto.

`reasons` são condições que degradam/error; `warnings` observações
(`machine_threshold_provenance_missing`, `machine_negative_health_rows`,
`machine_negative_health_last`, `observer_standby`, `activation_bank_empty`,
bank live presente, etc.). O relatório inclui contagens/idades/últimos registros,
anomalias por tabela e flags.

### Estado real observado (snapshot; contagens mudam)

No momento da verificação, com os bancos canônicos:

- readiness **degraded**; reasons:
  `kernel_sync_historical_errors`, `kernel_sync_seq_columns_full_null`,
  `gemelo_snapshots_stale`, `shadow_telemetry_stale`,
  `activation_bank_empty_but_live_bank_present`.
- warnings: `machine_threshold_provenance_missing`,
  `machine_negative_health_rows`, `observer_standby`.
- `gemelo_snapshots` 16 linhas (último `observer_standby`, campos
  phi/sigma/epsilon/pressure/bootstrap constantes, ciclos com duplicação/
  regressão), `shadow_telemetry` 16 (cycle anomaly/stale),
  `kernel_ternary_sync` 14 (erros históricos, `read_seq`/`read_writes` 100%
  NULL, stale); idade ~7.089 s.
- `machine_ternary_state` ~37 linhas, fresca (~1 min), com
  `machine_threshold_provenance_missing` e health negativo histórico;
  o default de limiares/classificação não grava provenance nos rows.
- ativações nativas `data/monitor/activation_vectors` vazia (0 NPZ); bank live
  `/tmp/omnimind/erika27b/vectors` com dezenas de NPZ (64×5120 float16 no
  exemplo) — o auditor reporta a diferença, não esconde.
- steer sem `runtime_config/steer_state.json` (`no_data`).
- side effects: bancos/steer inalterados durante o audit (sem escrita);

Isso **não** é "ready": as razões acima precisam ser tratadas/validadas. Em
particular: decidir se a bank nativa deve apontar/montar a captura 27B live ou
permanecer separada (não há decisão automática segura); preencher/validar
`read_seq`/`read_writes` ou documentar que são colunas mortas; separar
hardware×simulação e atualizar gemelo/shadow; decidir o estado de steer; e
revisar os limiares/provenance da máquina.

## Como rodar

```bash
cd /content/omnimind-native

# somando bancos/ativações/steer, sem HTTP (offline)
python3 scripts/audit_activity_readiness.py --no-http

# com probes HTTP no control plane (token via env/arquivo, nunca impresso)
python3 scripts/audit_activity_readiness.py \
  --base-url http://127.0.0.1:8081 \
  --json /tmp/omnimind/audits/activity.json \
  --md /tmp/omnimind/audits/activity.md

# wrapper equivalente
scripts/audit_erika_activity.sh --no-http
```

O script usa `server.erika_status.build_status` e probes somente em endpoints
read-only (`/health`, `/production/state`, `/erika/activations`, `/erika/affect`,
`/erika/motor`, `/erika/steer/status`, `/machine/state`, `/erika/status`,
`/kernel/ternary`). Ele **não** chama `/machine/ternary` default (que persiste)
nem `/daemon/tick` (que escreve). Saídas JSON/MD são `0600`; por padrão em
`/tmp/omnimind/audits/erika_activity_<ts>.{json,md}`, ou `--json`/`--md`.

Flags: `--no-http`, `--allow-unreachable`, `--allow-degraded`,
`--strict-side-effects` (exit 3 se bancos/steer mudarem durante a leitura),
`--strict-warn` (exit 1 se houver avisos), `--now` (epoch para reporte
reproduzível), `--gemelo-db/--machine-db/--act-dir/--steer-state/
--live-act-dir/--out-dir/--timeout`.

Exit codes: `0` OK (ready/standby; avisos permitidos), `1` degraded/error ou
falha HTTP (salvo `--allow-degraded`/`--allow-unreachable`), `2` uso/
infraestrutura/saída não writável, `3` violação de side-effect com
`--strict-side-effects`.

## O que é checado (resumo)

- SQLite: existibilidade/legibilidade, `quick_check`, `journal_mode`,
  `user_version`, `_migrations`, colunas obrigatórias, contagens, min/max ts,
  idade, último registro, NULLs, distribuições, `ok`/`skipped`/`error`/
  `health`, `read_seq`/`read_writes` (full-null), constantes de
  phi/sigma/epsilon/pressure/bootstrap, duplicações/regressões de cycle,
  status observer/standby, health negativo e falta de provenance de limiares.
- Ativações: contagem/idade/itens recentes (keys, shape/dtype, finite/empty) na
  configuração e, quando informado, a bank live; aviso quando a nativa está
  vazia e a live existe.
- Steer: ausente vs válido vs corrupto/inválido, sem engolir erro.
- HTTP: classe ok/no_data/degraded/unreachable/failing; `/health`,
  `/production/state`, `/erika/*`, `/machine/state`, `/erika/status`,
  `/kernel/ternary`; token por env/arquivo, nunca impresso.
- Side effects: hashes de bancos (principal/WAL) e steer antes/depois; com
  `--strict-side-effects`, alteração ⇒ exit 3. O próprio audit é read-only.

## Limites/atenção

- `/machine/ternary` default persiste; use `/machine/state` ou `?persist=false`
  em automações read-only. `/health` é público e expõe alguns caminhos/upstream;
  não use como autoritativo de segurança.
- `/erika/activations?vectors=true` carrega o array NPZ inteiro para o preview;
  há `limit` de arquivos, mas não um teto por arquivo. Use com consciência e
  evite exposição multiusuário até endurecer.
- `read_seq`/`read_writes` estão NULL em todas as linhas conhecidas; o auditor
  reporta cobertura nula, não inventa histórico. Constantes/frozen snapshots e
  anomalias de cycle são sinalizados, mas não corrgem os dados.
- A bank 27B live e a bank nativa são caminhos diferentes; a ligação/montagem
  é decisão operacional (o auditor apenas aponta a divergência).
- Sem rate limiting/semaphore no control plane; isso é hardening separado.
- Relatórios locais/0600: não publiquem brutos em Drive/HF público; sanitize/
  restringa antes de compartilhar.

## Testes/validação

```bash
cd /content/omnimind-native
python3 -m pytest tests/test_erika_status.py tests/test_erika_server.py \
  tests/test_audit_activity_readiness.py -q
python3 scripts/audit_activity_readiness.py --no-http
```

Cobrem: ready/standby/degraded/error, erros históricos de kernel, seq NULL,
steer corrupto, bank vazia vs live, ausência de bancos, no-write de
`/machine/state` e `?persist=false`, default persistindo em `/machine/ternary`,
NPZ afetar/motor/vectors/mtime, empty vs missing, política unreachable/allow,
exit codes e saídas 0600. Os testes usam bancos temporários e não tocam os
bancos reais.