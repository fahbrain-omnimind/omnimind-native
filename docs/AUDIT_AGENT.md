# Agente de auditoria de operações

**Status:** BASE / rascunho — não finalizado. O script e o prompt existem; a
integração automática com um CLI de modelo é uma decisão operacional pendente.

## Objetivo

Dar a um agente a base para auditar, em leitura:

- bancos de atividade da Erika (gemelo/shadow/kernel/machine) e ciclos;
- tickets/execuções e reconciliações de pendências;
- pastas de trabalho, backups, avaliações e o que ainda precisa ser feito;
- produzir ações prioritárias com evidência, risco e verificação.

O script `scripts/audit_ops.py` prepara a evidência de forma read-only. O
agente de modelo (mesmos CLIs/models da política de modelos) analisa o
relatório e as pastas e devolve o plano de próximos passos. Nada é corrigido
automaticamente.

## Como funciona

1. `scripts/audit_activity_readiness.py` roda o audit read-only da Erika
   (SQLite `mode=ro`, endpoints read-only; não chama `/machine/ternary`
   default, que persiste).
2. `scripts/audit_ops.py` inventaria relatórios de pendências/avaliações,
   conta marcadores de `PENDENCIAS_*`, lista pastas por categoria e extrai
   ações P0/P1/P2.
3. O prompt `prompts/audit_ops_agent.md` instrui o agente de modelo a usar
   esses dados, verificar evidências, separar dado/derivado/interpretação/
   limite e emitir `next_actions` com `requires_human_approval` quando
   necessário.
4. O relatório final é JSON/MD 0600; não vai para Git/HF público sem
   sanitização e aprovação.

## Execução

```bash
# audit completo (atividade + pastas + relatórios)
python3 scripts/audit_ops.py --out-dir /tmp/omnimind/audits

# só auditoria de atividade, sem varrer pastas
python3 scripts/audit_ops.py --no-activity --out-dir /tmp/omnimind/audits

# roots específicos (sobrescreve os padrões VM)
python3 scripts/audit_ops.py \
  --work-roots /caminho/work1,/caminho/work2 \
  --out-dir /tmp/omnimind/audits

# CI/strict: falha se a atividade não estiver ready/standby ou faltar root
python3 scripts/audit_ops.py --strict
```

Saídas: `audit_ops_<UTC>.json` e `.md`, modo 0600. Exit codes: 0 relatório
gerado (degraded é um achado), 1 erro exigível/atividade com erro, 2 uso/IO.
`--strict` retorna 1 se status não for `ok`.

Limitações do script:

- varredura de metadados; não lê PDFs/binários grandes;
- heurística de categoria por nome;
- `reports_runtime`/`runtime_config` são limitados a 2.000 arquivos por root
  no inventário de trabalho (o default é 2.000/root);
- não há `queue.sqlite` de tarefas nos caminhos consultados; a fonte de
  tickets é o relatório de pendências. Aponte outra raiz com `--work-roots`
  se a fila estiver em outro lugar;
- relatórios podem estar desatualizados, binários ou incompletos.

## Snapshot de referência (2026-12-10)

O audit completo rodou e gerou relatório local de ~1,9 MB. Resumo:

- **Atividade:** `degraded`. Reasons:
  `kernel_sync_historical_errors`, `kernel_sync_seq_columns_full_null`,
  `machine_ternary_stale`. Warnings:
  `activation_bank_empty`, `machine_negative_health_rows`,
  `machine_threshold_provenance_missing`, `observer_standby`.
- Bancos: `gemelo_snapshots` 512, `shadow_telemetry` 512,
  `kernel_ternary_sync` 510, `machine_ternary_state` 51; máquina com idade
  ~27.324 s; ativações nativas vazias; steer `no_data`; side effects
  inalterados.
- **Relatórios:** 518 arquivos de pendências/avaliações inventariados.
  Board: 39 `pending_sync_to_consolidadas`, 2 `pending_sync_to_ativas`,
  23 TODO, 258 PENDEN, 1 checkbox não marcado.
- **Tickets:** `pending_tasks_reconciliation` moveu 46 para completed com
  `forced_manual_user_confirmation` — tratar como item de confirmação
  humana, não como resolução automática. `pending_tasks_in_progress_triage`
  está vazio (0 em progresso). Há 4 P0 e 4 P1 de abertura em
  `pending_runtime_reconciliation` (Phase56, condensar board, manifesto
  pCloud, Phase14/56) + 3 reclassificações de board.
- **Pastas:** 4.125 arquivos / ~48,9 GB (metadados; inclui backups/archives),
  truncado por root; `app_delivery_workspace` 5, `docs/audit` 25,
  `reports_runtime` 2.000 (cap), `pending` 26, `runtime_config` 2.000 (cap),
  backups 63. Categorias: doc 866, evaluation 502, cycle 456, other 2.157,
  ticket 55, backup 78, data 4, code 7.
- **Ações:** 26 candidatas (P0/P1/reconciliação), com duplicatas removidas
  por fonte; o agente deve dedupe e priorizar.

## Modelo e custo

Use `scripts/list_free_models.py` para descoberta completa; não fixe modelo
a priori. Para contexto longo/auditoria, prefira
`nvidia/nemotron-3-ultra-550b-a55b:free` (1M); para tarefas curtas, Solar
Mini 4.5 (`upstage/solar-mini-4-5`; preço atual ~US$ 0,01/M entrada e
0,04/M saída na listagem). Se free/capacidade falhar, tente o próximo
gratuito da lista e registre modelo/preço/capacidade. Nemotron é de
raciocínio; use `content`, não `reasoning`.

Testes:

```bash
pytest -q tests/test_audit_ops.py tests/test_list_free_models.py
```

## Segurança e publicação

- Somente leitura nos bancos/pastas; o script escreve só o relatório 0600.
- Não commite dados, PDFs, Parquet, pesos, tokens ou caminhos absolutos.
- O repo e o acervo continuam privados/base; publicação só após aprovação,
  sanitização e confirmação de licença.
- Relatórios podem conter nomes de tarefas/serviços; trate como internos.
