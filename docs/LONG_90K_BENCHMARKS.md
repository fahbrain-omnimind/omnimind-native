# Turnos longos 90k, coding e baterias de validação

> STATUS: BASE / RASCUNHO — evidências de 2026-12-10; não é benchmark
> final. Gemma is out of scope in this VM; Erika 27B Qwen is the target.

## Erika 27B / L4 — evidência já obtida

- 76k: prompt 9.652, 206 completion, 144,72 s; resposta correta.
- 90k: prompt 89.648, 128–233 completion, 169,26 s; com cache 24,79 s
  (89.644 cached); Dado/Interpretação/Limitação; `finish: stop`.
- Pensamento 512: 147 completion/11,39 s; coding 1024: 326/24,46 s;
  `ZeroDivisionError` corrigido; ambos `stop`.
- 2 cargas grandes simultâneas: HTTP 500; sequencial OK. 1 grande + 1 pequena,
  série longa/repetição e 2048/4096: pendentes.
- VRAM ~19,49 GiB/23,03; RAM 52 GiB/47 disponíveis; sem OOM; RSS llama-server
  +~308 MB em 10 probes (causa não atribuída).
- Backup validado `20261210T133225Z-2b4a245c` (353 arquivos/127.141.472
  bytes), incluindo os logs de 90k coding; o run `133109Z` (353/
  127.073.562) permanece válido; o `130225Z` foi descartado.

## Rodada 90k de coding (proxy Erika)

- Prompt truncado em 30k caracteres para caber no contexto; prompt de
  **84.365 tokens** (limite do servidor 90.112).
- Run `max_tokens=1024`: 1.024 completion (teto atingido), 102,352 s,
  3.649 chars; resposta parcial (truncada no teto).
- Run `max_tokens=4096`: **1.832 completion**, 183,372 s, 6.111 chars,
  uso total 86.197 tokens (abaixo do teto); resposta termina em “fora do
  escopo”, indicando conclusão. Cache de prompt 84.361.
- A resposta é revisão de `scripts/ops_telemetry.py`: problemas de erro em
  `_http_json`/`_process_snapshot`/`_npz_counts`, patch/testes/fora de
  escopo. **Não foi aplicada/testada**; é saída de modelo, não prova de
  correção. O prompt/resposta foram copiados para `logs/` de 90k para o
  backup; o manifesto de coding segue scaffold, com este proxy registrado.
- Gemma local não rodou e está fora de escopo nesta VM; o alvo é Erika Qwen.
  2 cargas grandes ainda dão 500; 1 grande + 1 pequena/série/2048/4096 pendentes.

## Gemma-4 / omni_worker — estudo, não esta VM

- A monografia descreve Gemma-4 E4B/12B-QAT/31B/26B-A4B em GGUF local em
  Kaggle/T4/`omni_worker`: 620 execuções, 1.760 cenas V10, 800 runs cognitivos,
  5.099 Rorschach; 36 arquivos de julgamento; cobertura assimétrica.
- `omni_worker` desenhado para dual-brain 12B Analyst + E4B Executor em L4
  (pico 9.210 MiB), com API loopback; não está rodando agora. Erika ocupa
  8098/18098; não há GGUF de Gemma local.
- Resultados citados: coding 50/60 com Analyst vs 0/20 sem; diag 80 células
  (52,5% íntegras no controle); spectral/Phi; 288 agent-runs; N=3 para
  correlação perfil-falha (exploratório, não predição).
- Para testar Gemma local: baixar GGUF (tamanho/licença/VRAM), parar/offload
  Erika, definir 90k/2048/4096, medir; sem copiar `omni_worker` ou estímulos.

## `batteries/coding_long_90k`

Manifesto de scaffold: 6 tarefas (review/fix, performance, refactor, testes,
segurança, pipeline de dados), 90k, max_tokens 1024, thinking, sequencial,
métricas (tokens/latência/VRAM/RSS/qualidade/testes/truncamento/backup).
Não executado. Erika pode ser proxy; Gemma só após download/VRAM/aprovação.

## Protocolo de turno longo

1. Isolamento: sessão/requisição própria; sem resíduo; seed/params registrados.
2. Contexto: medir prompt tokens; 90k com margem; não encurtar silenciosamente;
   registrar truncamento/cache.
3. Saída: max_tokens explícito; thinking separado; `finish`; validar conteúdo.
4. Recurso: VRAM/RSS/contexto antes/depois; reiniciar se crescimento sem limite.
5. Concorrência: sequencial; 1 grande + 1 pequena; 2 grandes simultâneas só
   como teste de falha, não promessa (500 observado).
6. Série: repetições para estabilidade; 2048/4096; 1M só com modelo/memória.
7. Backup/telemetria: incluir prompt/response/probes em runtime privado; NPZ
   ativos/arquivados preservados; não apagar.
8. Integração: Hermes/MCP/tools read-only; cognição como diagnóstico, não
   substituta; backup 30 min/retention 2.

## Pendente

- Executar coding/90k com Erika e registrar evidência (seis tarefas, não só o proxy).
- Executar série longa/repetição; 1 grande + 1 pequena; 2048/4096.
- Aplicar/testar a revisão de coding do proxy Erika.
- Fallback/1M/visão/direct Hermes↔Erika; restore; proxy de I/O real.
- Baterias psicodiagnósticas: só manifesto/validação, não execução.
- Gemma-4/omni_worker: estudo/monografia, fora de escopo nesta VM; não executar aqui.