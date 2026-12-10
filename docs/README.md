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
- `ENV_AUDIT_2026-12-10.md` — PyPhi/native/daemons/Rust: referência
  `omnimind-kilombo-sovereign-live` (não `omni_worker`), lock de 26 pacotes,
  status instalado, instalador `bootstrap_env.sh`/`runtime_doctor.py` e política
  falha-fechada (BASE).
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
- `OMNI_WORKER_READONLY_AUDIT.md` — leitura atual do omni_worker, processos/
  portas, baterias e limites; `prompts/omni_worker_readonly_agent.md`.
- `ERIKA_REVIEW_MODE.md` — fluxo de revisão da Erika de código/mudanças com
  evidência e testes; `prompts/erika_review_code.md` — prompt pronto.
- `HERMES_ARCHITECTURE_DIRECT_INTERACTION.md` / `HERMES_ROUTING_FALLBACKS.md` —
  arquitetura/interação direta e valores de roteamento/fallback/auxiliary/
  contexto/turnos; `prompts/hermes_architecture_read_agent.md`.
- `HERMES_CONTEXT_COMPACTION.md` — Solar Mini 524k, compaction 0.90 (10%
  restante), target 0.20, backup/config e ressalva 1M/520k (BASE).
- `MODEL_ROUTING.md` — matriz de testes, descoberta dinâmica (438/14/33), 550B e Solar Mini.
- `PSYCHODIAGNOSTIC_BATTERIES_VALIDATION.md` + `batteries/psychodiagnostic_v10/manifest.json`
  — inventário/validação das baterias; scaffold, sem execução/clinical/PHI.
- `LONG_90K_BENCHMARKS.md` + `batteries/coding_long_90k/manifest.json` — turno
  90k coding proxy Erika e scaffold Gemma/série.
- `RUST_PAYLOAD_AUDIT.md` + `scripts/audit_rust_payloads.py` — 449 core Rust,
  link PyO3 corrigido via maturin (12/12; `OMNIMIND_PY_BUILD.md`),
  varredura JSON/CSV de zeros/vazios.
- `HERMES_CONTEXT_COMPACTION.md` — Hermes context/compaction (524k, 0.90)
  e ressalvas de 1M/520k (BASE).
- `PYPHI_AUDIT_2026-12-10.md` / `PENDENCIAS_2026-12-10.md` — PyPhi 1.2.0
  3.9 vs 3.14, malha `no_recurrent_scc`, logs/smoke, split de lock e backlog
  P0–P3 (BASE).
- `requirements-pyphi.txt` + `scripts/bootstrap_pyphi_env.sh` — PyPhi 1.2.0
  em Python 3.9 (`.venv-pyphi39`), separado do runtime 3.14.
- `requirements-runtime.txt` — 25 pacotes; PyPhi não entra no 3.14.
- `requirements-tools.txt` + `scripts/build_omnimind_py.sh` — toolchain
  black/ruff/maturin/pytest/numpy/psutil e build/instalação do PyO3.
- `scripts/audit_ops.py`, `scripts/list_free_models.py`, `scripts/fetch_hf_math_subset.py`,
  `scripts/analyze_npz_archive.py`, `scripts/ops_telemetry.py`, `scripts/ops_cycle.sh`
  — implementação.
- `prompts/audit_ops_agent.md`, `prompts/omni_worker_agent.md`,
  `prompts/omni_worker_readonly_agent.md`, `prompts/erika_review_code.md`,
  `prompts/hermes_architecture_read_agent.md` — prompts.
- `tests/test_audit_ops.py`, `tests/test_list_free_models.py`,
  `tests/test_ops_telemetry.py`, `tests/test_psychodiagnostic_manifest.py`,
  `tests/test_coding_long_90k_manifest.py`,
  `tests/test_audit_rust_payloads.py` — testes.

## Decisões e histórico

- `adr/` — registro de decisões (comece por ADR-0001; ADR-0002 NPZ/backup/
  telemetria; ADR-0003 Hermes/roteamento/fallback/turnos).
- `PORTING_LOG.md`, `RESEARCH_REPORT.md` (arquivar/se marcar histórico), `lcov.info`
  (se não for público).

## Regras

- Todo documento tem status; `BASE` não é final.
- Nada de segredos, caminhos absolutos, PHI ou dados privados em arquivos públicos.
- Atualizar este índice quando criar/remover docs.
- Corrigir ortografia/repetições; não propagar erros do autor.
