# Documentação — índice e status

> STATUS: BASE / RASCUNHO — não finalizado. Esta página é o porta de entrada;
> use o protocolo em `REVIEW_PROTOCOL.md` antes de tratar qualquer item como
> público ou estável.

## Comece por

- `../README.md` — visão, licença, modelos, MCPs e testes.
- `REVIEW_PROTOCOL.md` — status, checklist, ADR e regras de publicação.
- `adr/0001-base-draft-e-licenca-apache-2.md` — decisão de licença/base e
  consequências.
- `MAPAMENTO_I5_BASE_TECNICA.md` — i5 → nativo, 25 módulos, brechas e próximos
  passos (BASE).
- `MAPAMENTO_KILOMBO_SOVEREIGN_LIVE.md` — repo live `ebe4c1f5` × nativo,
  paridade/gaps e o que não portar (BASE).
- `MAPAMENTO_DADOS_E_DOCS.md` — dados, HF, política público/privado, inventário
  e checklist de publicação (BASE).

## Arquitetura e operação

- `../ARCHITECTURE.md`, `../COMECE_AQUI.md`, `../DEPLOYMENT.md`,
  `../QEMU_KERNEL_MODULE.md`, `../GIT_SYNC.md`.
- `STATUS_2026-12-10.md`, `ACOMPANHAMENTO_SESSAO_20261209.md`,
  `BACKUP_SUPERVISOR.md`, `SUPERVISOR_DUAL_MODE.md`, `OPERATIONAL_FLOW_BENCHMARK.md`.
- `ERIKA_90K_L4_VERIFICATION.md` — carga 75k–90k na L4, visão (não testada),
  pensamento/max tokens, MPS/NPZ, concorrência e limites (BASE).
- `OPS_BACKUP_TELEMETRY.md` — backup a 30 min, NPZ ativos/arquivados,
  análise, telemetria PID/memória/GPU e evidências do dia (BASE).
- `KERNEL_SYSTEM_AUDIT.md`, `KERNEL_TERNARY_BRIDGE.md`, `DAEMON54_GEMELO_NATIVE_ARCHITECTURE.md`,
  `PYTHON_NATIVE_PORT.md`, `PARITY_DIVERGENCES.md`, `KILOMBO_STANDARD_ALIGNMENT.md`,
  `NATIVE_MPS_EXPORT.md`, `QDRANT_GENETIC_RUST_ADAPTER.md`.

## MCPs e dados

- `HYPERGRAPH_MCP.md`, `MCP_STATE_READONLY.md`, `KNOWLEDGE_SEARCH.md`,
  `AVMM_DATA_POLICY.md`, `ERIKA_SERVER_INTEGRATION.md`, `ERIKA_ACTIVITY_READINESS.md`.
- `MCP_HERMES.md` — configuração dos MCPs no Hermes (venv mcp<2, env, pegadinhas).
- `HF_DATA_SELECTION.md` — inventário/seleção dos repos HF (núcleo math ~0,33 GB; sem os 15 GB).
- `studies/` — auditorias/estudos; tratar como restrito quando houver PHI/terceiros.

## Operações, auditoria e modelos

- `AUDIT_AGENT.md` — workflow read-only de atividade/tickets/ciclos/pastas e o prompt do agente.
- `OMNI_WORKER_AGENT_PLAN.md` — mapa público/privado, papéis, autonomia e
  distribuição de frentes no `omni_worker` (BASE; não copiar).
- `ERIKA_REVIEW_MODE.md` — fluxo de revisão da Erika de código/mudanças com
  evidência e testes; `prompts/erika_review_code.md` — prompt pronto.
- `MODEL_ROUTING.md` — matriz de testes, descoberta dinâmica (438/14/33), 550B e Solar Mini.
- `scripts/audit_ops.py`, `scripts/list_free_models.py`, `scripts/fetch_hf_math_subset.py` — implementação.
- `scripts/analyze_npz_archive.py`, `scripts/ops_telemetry.py`, `scripts/ops_cycle.sh` — análise de NPZ ativos/arquivados, telemetria e ciclo.
- `prompts/audit_ops_agent.md`, `prompts/omni_worker_agent.md`, `prompts/erika_review_code.md` — prompts.
- `tests/test_audit_ops.py`, `tests/test_list_free_models.py`, `tests/test_ops_telemetry.py` — testes.

## Decisões e histórico

- `adr/` — registro de decisões (comece por ADR-0001).
- `PORTING_LOG.md`, `RESEARCH_REPORT.md` (arquivar/se marcar histórico), `lcov.info`
  (se não for público).

## Regras

- Todo documento tem status; `BASE` não é final.
- Nada de segredos, caminhos absolutos, PHI ou dados privados em arquivos públicos.
- Atualizar este índice quando criar/remover docs.
- Corrigir ortografia/repetições; não propagar erros do autor.
