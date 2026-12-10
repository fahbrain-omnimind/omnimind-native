# Omni_worker — auditoria somente leitura

> STATUS: BASE / RASCUNHO — 2026-12-10. Não escrevi, copiei, transfiri,
> executei batelada ou alterei o repo `omni_worker`. Só li/inventariei.

## Escopo e regras

- Repo ativo: `omni_worker` (fora deste repo), branch `master`; `git status`
  limpo na inspeção.
- Referência read-only: `omnimind-kilombo-sovereign`; não trabalhar em
  `omni_node`.
- Não buscar recursivamente em `/content/drive`; não usar segredos em args/
  logs; não rodar `rm`, upload, push, GPU longa ou publicação sem aprovação.
- Leitura permitida: docs, AGENTS, scripts, casos, resultados, git/status.
- Execução de testes/scripts só se read-only/sem efeito colateral e com
  escopo explícito; o repo tem regras próprias (não editar sem necessidade).

## O que opera / o que não opera agora

Processos observados:
- Erika 27B: `erika_gguf_server` em `127.0.0.1:8098`, llama-server em
  `18098` (modelo 16 GB, ctx 90k).
- Control plane `8081` (uvicorn, código antigo nas novas rotas).
- Hermes gateway/sessão; MCP `omnimind-state`, `omnimind-hf`,
  `omnimind-hypergraph`.
- **Não** estava rodando `omni_worker` nem os dois cérebros Gemma-4 do estudo
  (:8098/:8099 no desenho do estudo). As portas 8098/18098 pertencem ao
  Erika; para rodar o dual-brain seria preciso parar/offload/outro dispositivo
  e aprovação.
- Não há GGUF de Gemma local; só vocabulários/parsers e o modelo Erika. Os
  runs Gemma-4 da monografia são Kaggle/T4/`omni_worker`.

## Capacidades e baterias mapeadas (leitura)

- `coding_battery` (`cases.json`, runner, `victim`): 29 tarefas PLE; 60 runs;
  50/60 com Analyst; 0/20 sem Analyst; 16/16 detecções afetivo-segurança.
- `refactor_battery`: refatoração/avaliação de qualidade; não executada aqui.
- `supervisor_battery`: detecção afetivo-segurança; 16/16 no relatório.
- `gemma4_diag_battery`: 80 células/40 linhas no pack público; 52,5% íntegras
  vs 47,5% degeneradas no controle; 40/40 válidos na condição contínua.
- `music_experiment`: bateria musical, manifesto/atribuições; não executada.
- `cosmo_queue_10k.py`: fila/cosmo; não executada.
- `process_ledger.py` (/proc, tick 2 s, snapshot 300 s, máx 32 MB) e
  `archive_worker_state.sh` (tar com exclusions) existem; não rodados aqui.
- `review_loop.py`, `code_index_search.py`, `free_router_mcp.py`, ACP nativo
  (`kilo/devin/agy acp`), watchdog 60 s e `start_omni_worker.sh` estão no
  inventário; não iniciei nada.
- Evidence: `omni_worker_evidence.sqlite`/DOI `10.34740/kaggle/w/123754`;
  resultados de codificação, diag, spectral/Phi e ablação estão documentados
  na monografia; não foram reexecutados.

## O que os resultados dizem (com estatuto)

- Com Analyst 12B: 50/60 reparos compiláveis (83,3%); sem Analyst 0/20.
- E4B: submissão prematura 96,8% (30/31), 0/31 resolvidos; 12B-QAT:
  74,3% timeouts (139/187), 22/187 resolvidos; 31B: 23/70 resolvidos.
- Diag: 80 células, 52,5% íntegras vs 47,5% degeneradas no controle; 40/40
  válidos na condição contínua documentada.
- Spectral: IPR/eff_rank/chi_max por cérebro; Phi blanket 0,0000/E[Φ] 0,0017;
  não confundir com Φ causal/IIT completo.
- Exploratório: correlação perfil-falha N=3; não é predição confirmada.
- Esses dados são da monografia/evidence, não de nova execução nesta sessão.

## Integração sem copiar

- Usar capacidades/procedimentos (baterias, runner, métricas, schema) como
  referência; não copiar código/estímulos/PHI.
- `omni_worker` read-only: mapear, auditar, validar com testes herméticos;
  GPU/upload/publicação/cópia/push exigem aprovação.
- Baterias ficam para validação futura; psicodiagnóstico novo não é rodado.
- Coding/90k: usar Erika como proxy local; Gemma local só após download/VRAM/
  aprovação; 2 cargas grandes simultâneas 500; sequencial OK.
- Hermes: expor capacidades read-only via MCP/tools; não mexer no repo alheio;
  config local/sem segredos.

## Pendentes/decisões

- Rodar o dual-brain? Requer portas/VRAM/modelo Gemma/aprovação; Erika
  ocupa 8098/18098.
- Rodar baterias? Requer escopo/charges/evidência; não agora.
- Revisar `backup_complete_memory_and_research.py` falso positivo? É outro
  repo; não alterei; corrigir lá com checagem real de tar/upload.
- Drill/restore e backup do omni_worker? Fora do escopo read-only.