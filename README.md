# OmniMind Native

> **STATUS: BASE / RASCUNHO — não finalizado.** O repositório é privado por ora.
> Documentos, READMEs e decisões são avaliados continuamente; nada aqui deve
> ser tratado como público ou estável sem revisão.

OmniMind Native reúne o núcleo nativo (Rust, C/C++ e Python) do sistema
OmniMind: integração com kernel/QEMU, estado e sombra (gemelo), afetividade,
workspace, memória, IIT/admissibilidade e a camada de controle Erika. O foco é
reduzir Python no caminho crítico e manter contratos verificáveis.

## O que está aqui

- `crates/` — crates nativas (ternary, septenary, bayesian, vector, shm, shadow,
  consciousness, affect, iit, py, kernel-core, workspace-core, integration-loop,
  admissibility).
- `kernel_module/` — módulo de kernel GPL-2.0 (`omnimind_ternary.c`); preservado
  como está, fora do escopo Apache-2.0.
- `qemu_kernel_module/` — módulo Rust para QEMU, licenciado Apache-2.0.
- `server/`, `mcp/`, `scripts/`, `deploy/` — control plane Erika, MCPs read-only,
  automação e systemd.
- `docs/` — arquitetura, status, estudos, MCP e os mapeamentos base
  `MAPAMENTO_I5_BASE_TECNICA.md`, `MAPAMENTO_KILOMBO_SOVEREIGN_LIVE.md` e
  `MAPAMENTO_DADOS_E_DOCS.md`.
- `tests/` — suíte Python/CI; os testes Rust estão nos crates.

## Frentes recentes

- `docs/HERMES_ARCHITECTURE_DIRECT_INTERACTION.md` / `HERMES_ROUTING_FALLBACKS.md` —
  mapa de arquitetura/interação direta e valores verificados de roteamento,
  fallback, auxiliary, contexto e turnos; prompt de leitura e ADR-0003.
- `batteries/psychodiagnostic_v10/manifest.json` + `docs/PSYCHODIAGNOSTIC_...`
  — inventário de baterias/validação; scaffold, sem execução/clinical/PHI.
- `docs/RUST_PAYLOAD_AUDIT.md` + `scripts/audit_rust_payloads.py` — 449 core
  Rust passados, link PyO3 separado, varredura de JSON/CSV e revisão de
  zeros/vazios.
- `docs/LONG_90K_BENCHMARKS.md` + `batteries/coding_long_90k/manifest.json` —
  turno 90k coding com Erika (84.365 prompt; 1.832/4096) e scaffold para
  Gemma/validação; não aplicar/testar a saída ainda.
- `docs/OMNI_WORKER_READONLY_AUDIT.md` + `prompts/omni_worker_readonly_agent.md`
  — leitura do omni_worker, processos/portas, baterias e fronteira de
  aprovação; sem copiar/alterar.
- `docs/ENV_AUDIT_2026-12-10.md` + `requirements-runtime.txt`,
  `scripts/runtime_doctor.py`, `scripts/bootstrap_env.sh` — PyPhi/native/
  daemons/Rust são do repo vivo (não do omni_worker), lock de 26 pacotes,
  status instalado e instalador de venv fail-closed (teste 4/4; CI smoke ok).
- `docs/HERMES_CONTEXT_COMPACTION.md` — Solar Mini 524k, compaction 0.90
  (10% restante), target 0.20, backup/config e ressalva de 1M/520k (BASE).
- `docs/OMNIMIND_PY_BUILD.md` + `requirements-tools.txt` +
  `scripts/build_omnimind_py.sh` — build PyO3 com maturin (não `cargo build`),
  wheel cp314, import OK e 12/12 testes PyO3; core 449/0; clippy sem
  warnings.
- `docs/PYPHI_AUDIT_2026-12-10.md` + `PENDENCIAS_2026-12-10.md` +
  `requirements-pyphi.txt`/`bootstrap_pyphi_env.sh` — PyPhi 1.2.0 só em
  Python 3.9 (3.13/3.14 falham em `collections.Iterable`), malha
  `no_recurrent_scc`, logs/smoke, split de lock e backlog P0–P3 (BASE).
- `batteries/coding_large/` — bateria grande com Erika (10 cases × rodadas,
  max_tokens explícito, isolamento, ledger fora do repo); sem download de Gemma.

## Licença

Apache-2.0 para o código original (`LICENSE`, `Cargo.toml`,
`qemu_kernel_module/`). O componente `kernel_module/omnimind_ternary.c`
permanece GPL-2.0 e não é coberto pelo Apache-2.0; ver
`THIRD_PARTY_LICENSES.md`. Auditais históricos podem ainda citar a licença
anterior (CC-BY-NC-ND-4.0); isso é registro histórico, não a licença atual do
repositório.

## Modelos e contas

- Conta free / tarefas pesadas: `nvidia/nemotron-3.5-super-vl:free` e
  `nvidia/nemotron-3-ultra-550b-a55b:free` (550B, 1M) via OpenRouter, ou os
  modelos Nemotron 3.5 via `NVIDIA_API_KEY` (por exemplo,
  `nvidia/nemotron-3.5-super-vl-120b-a12b` na API da NVIDIA).
- Conta com crédito: `upstage/solar-mini-4-5` via OpenRouter (preço atual
  ~US$ 0,01/M entrada e 0,04/M saída na listagem).

Ver `docs/MODEL_ROUTING.md` para a matriz de testes, a descoberta dinâmica
(438 modelos / 14 gratuitos no snapshot de 2026-12-10) e o acervo
vetorizado/livros. `python3 scripts/list_free_models.py` lista o catálogo
completo e separa os gratuitos; não fixe modelo a priori.

O caminho é o provedor direto (OpenRouter/NVIDIA); o opencode é o CLI client.
Não há um proxy próprio no meio.

## MCPs

Três servidores locais read-only, configurados no opencode e no Hermes:

- `omnimind-state` — estado/SQLite/GGUF/NPZ read-only.
- `omnimind-hypergraph` — hipergrafo público AVMM (90 repos, 47.578 nós).
- `omnimind-hf` — Parquet/DuckDB/search vetorial.

O Hermes usa o venv dedicado `/opt/omnimind-mcp-venv` (MCP SDK 2.x quebra a API
`FastMCP` dos scripts; o venv mantém `mcp<2` + duckdb/numpy/pyarrow). O
`omnimind-hf` aponta para `/tmp/data/avmm/hg-public`; o acervo fornecido foi
selecionado em `docs/HF_DATA_SELECTION.md` (39 arquivos/~0,33 GB), e o
`mathematics_neuro_engineer` exato ainda não foi localizado. Ver
`docs/MCP_HERMES.md`.

## Operações, auditoria e descoberta de modelos

- `scripts/audit_ops.py` + `docs/AUDIT_AGENT.md` +
  `prompts/audit_ops_agent.md`: audit read-only de atividade, tickets,
  ciclos e pastas; o agente de modelo produz o plano de ações. Não escreve
  nos bancos/pastas.
- `scripts/list_free_models.py`: descoberta completa de modelos e lista de
  gratuitos; a "preferida" é heurística, não restrição.
- `scripts/fetch_hf_math_subset.py`: baixa só o núcleo matemático/vetorizado
  (~0,33 GB), não os 15 GB do acervo.
- `tests/test_audit_ops.py`, `tests/test_list_free_models.py`, `tests/test_ops_telemetry.py`: cobertura dos novos caminhos.

## Operação 90k, backup e telemetria

- `docs/ERIKA_90K_L4_VERIFICATION.md` — carga 75k–90k na L4, visão (não testada),
  pensamento/max tokens, MPS/NPZ, concorrência e limites (BASE).
- `docs/OPS_BACKUP_TELEMETRY.md` — backup a cada 30 min com NPZ ativos/arquivados,
  análise de 133 arquivos, telemetria de PID/RSS/VSZ/GPU/backup/probe e evidências.
- `scripts/analyze_npz_archive.py` — analisa ativos + arquivados sem alterar NPZ.
- `scripts/ops_telemetry.py` — coleta read-only de processos, memória/GPU, NPZ,
  backup e feedback; `--probe` mede latência/tokens.
- `scripts/ops_cycle.sh` — ciclo de análise + telemetria (30 min por padrão).
- `config/backup_supervisor.local.json` — config local ignorada por conter
  caminhos; inclui 90k, logs/probes, análise e telemetria.

## CLI do sistema operacional e integração de baixa latência

O agente/CLI é a camada de operação do sistema, não apenas uma interface de
chat. Ele deve ser local-first, read-only no essencial e desenhado para uma
comunidade com baixa integração de kernel: contratos explícitos, falha fechada,
sem dados privados em caminhos públicos e rastreabilidade de decisões. A
integração de leitura passa pelos MCPs (estado, hipergrafo, Parquet/vec search),
permitindo consultar o sistema sem escrever segredos ou dados sensíveis. Essa
é uma premissa de projeto, não uma promessa de desempenho: medir antes de
escalar.

## Documentação e revisão

- `docs/REVIEW_PROTOCOL.md` — status, checklist, ADR e regras de publicação.
- `docs/adr/` — decisões e rastreabilidade (comece por ADR-0001).
- `docs/README.md` — índice da documentação.
- Os `MAPAMENTO_*` são base, não finalizados.

## Testes

CI: `cargo test --workspace --exclude omnimind-py` (449 nesta rodada),
teste PyO3 separado via `maturin develop` (12/12; link/libPython corrigido)
e gates de segurança/licença. Rode `bash scripts/security_check.sh` antes de
commitar. Python: `pytest -q` (255 passados nesta rodada), incluindo
manifestos de psicodiagnóstico/coding e a varredura de payloads.

## Segredos e dados

Nunca commite tokens, chaves, dados privados, pesos, Parquet/GGUF/NPZ ou caminhos
absolutos. Dados públicos vão para o Hugging Face; privados ficam separados.
Os estudos mantêm rastreabilidade de decisões, mas não repetem erros de
digitação: revisão de português/ortografia faz parte do checklist.
