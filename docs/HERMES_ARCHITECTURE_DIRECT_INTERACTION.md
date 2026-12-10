# Arquitetura Hermes e interação direta

> STATUS: BASE / RASCUNHO — primeira leitura/verificação em 2026-12-10.
> Não é uma auditoria completa do código-fonte; é o mapa inicial e a
> verificação do que os comandos/configuração do ambiente já mostram.

## O que foi verificado neste ambiente

- Hermes Agent **v1.0.0** (2026.9.24), stable, local, commit
  `2e0157dd9307`; Python 3.14.9; OpenAI SDK 2.54.0; atualizado.
- **42 skills** habilitadas: 39 builtin e 3 locais
  (`repo-documentation-and-release`, `agent-session-recovery`,
  `local-llm-serving-ops`). Nenhuma desabilitada.
- **3 servidores MCP** habilitados: `omnimind-state`,
  `omnimind-hf` e `omnimind-hypergraph`, todos com ferramentas `all`.
- **1 sessão** ativa nesta conversa.
- Configuração relevante:
  - `model.provider = nous`;
  - `model.model` não definido (o provedor/serviço define o modelo);
  - `agent.max_turns = 150`;
  - `model.context_length` não definido;
  - `auxiliary.vision.provider = auto` e `auxiliary.compression.provider = auto`;
  - `fallback_providers = []`; `hermes fallback check` informa que não há
    provedores de fallback.
- `--max-turns` na linha de comando: máximo de iterações de ferramentas por
  turno; padrão `unlimited`, salvo `agent.max_turns` na config. O valor atual
  é **150**, não 90. A seção que foi passada diz “padrão 90”; essa afirmação
  não corresponde ao config desta instância. Não alterei a config viva.
- Não há GGUF de Gemma local: apenas o modelo Erika 27B (16 GB) e arquivos
  de vocabulário/parsers do llama.cpp. Os runs Gemma-4 da monografia foram em
  Kaggle/T4/`omni_worker`, não nesta VM.

## Mapa de arquitetura (primeira leitura)

1. **CLI/TUI e gateway**: `hermes` é o ponto de entrada; o gateway mantém a
   sessão, o contexto e as ferramentas. O CLI aceita modo não interativo,
   `yolo`, `--max-turns`, `--run-budget`, `--checkpoints`, worktree e
   continuidade.
2. **Tools e MCP**: ferramentas builtins e servidores MCP são chamadas por
   `server:tool`; o estado, HF e hipergrafo estão conectados. A ferramenta é
   o contrato de capacidade; o skill é o procedimento/roteamento.
3. **Skills**: procedimentos instalados (local/builtin) com trust e status.
   Eles não substituem teste/evidência; podem orquestrar leitura, auditoria
   e respostas.
4. **Memória/sessões**: sessões, continuidade e memória; este ambiente tem
   uma sessão ativa. A memória é separada do contexto e dos pesos.
5. **Roteamento/fallback/auxiliary**: modelo principal, provedores auxiliares
   (visão/compressão) e cadeia de fallback; `auto` herda o principal. A
   config atual não tem fallback; isso precisa ser testado antes de depender
   de troca automática.
6. **Segurança/approval**: ferramentas, MCP, escopos e confirmações; a regra
   de ouro é não colar segredos e não deixar efeito colateral em operações
   read-only.
7. **Backup/telemetria**: o ambiente tem backup a 30 min, telemetria
   PID/GPU/NPZ/feedback e análise de NPZ; a integração com Hermes é por
   ferramentas/MCP, não por acesso direto aos arquivos sem escopo.

## Interação direta: caminhos possíveis

- **CLI não interativo**: útil para leitura/auditoria com `hermes -z --yolo`
  e `--max-turns`/`--run-budget`; ainda assim, tratar como sandbox e
  revisar artefatos. Não usar `yolo` sem escopo/limite.
- **MCP/tool calls**: chamar `omnimind-state`, `omnimind-hf`,
  `omnimind-hypergraph` e ferramentas do sistema; `hermes mcp list` e
  `hermes tools list` mostram o que está disponível.
- **Skills**: usar `local-llm-serving-ops` para contexto/VRAM/NPZ/backup e
  `repo-documentation-and-release` para documentação/commit; outras skills
  para tarefas específicas.
- **Local vs cloud**: llama.cpp/llama-server ou o servidor Erika em
  `127.0.0.1` para inferência local; provedores cloud (OpenRouter/NVIDIA)
  para modelos maiores/raciocínio. Não fixar modelo a priori: descobrir o
  catálogo, medir capacidade/custo/latência e usar fallback. O 550B free,
  Solar Mini 4.5 e o 120B da NVIDIA são candidatos; disponibilidade/free
  rotacionam.
- **Hermes ↔ Erika/omni_worker**: a integração direta pode ser por MCP/
  ferramentas, HTTP local ou IPC; o caminho seguro é read-first, com
  aprovação para GPU/upload/publicação/cópia. Não confundir o modelo Erika
  (Qwen3.5 27B) com os Gemma-4 do estudo; são famílias diferentes.

## Atividade de leitura/conferência

O prompt `prompts/hermes_architecture_read_agent.md` descreve um agente de
leitura/verificação: ler docs/fonte, rodar comandos read-only (`--version`,
`mcp list`, `skills list`, `tools list`, `config get`, `fallback check`),
citar versão/arquivo/comando, separar verificado/hipótese/pendente e não
inventar. A primeira passada já verificou o que está nesta seção; a
auditoria de código-fonte completa e a prova de fallback/1M/visão/direct
Hermes↔Erika continuam pendentes.

Formato de entrega sugerido:

1. mapa de componentes e fluxo de dados;
2. matriz de comandos/flags/MCP/skills com resultado;
3. diferenças entre documentação e config real;
4. lacunas e riscos;
5. plano de teste read-only e de integração com Erika/omni_worker;
6. evidências e limitações.

## Integração com cognição e funções

- Exposer capacidades (busca, estado, NPZ, telemetria, backup, código) como
  ferramentas/MCP read-only; cognição (IIT/MPS/affect/malha) como ferramentas
  de diagnóstico, não como substituta do LLM.
- Long turns de 90k: Erika está validado para 90k em um pedido; 2 cargas
  grandes simultâneas retornaram 500; sequencial funciona. O próximo teste é
  coding/90k e série longa.
- Model routing: local para latência/privacidade; cloud para 1M/550B/120B;
  fallback para rate-limit; `agent.max_turns` para limitar iterações;
  `model.context_length` explícito para modelos customizados de 1M.
- Segurança: config local 0600/ignorado pelo git; nenhum segredo em docs;
  omni_worker read-only; GPU/upload/publicação/cópia com aprovação.

## Limitações/pendente

- Auditoria de código-fonte Hermes completa: não feita; a leitura é CLI/config/docs.
- Fallback: nenhum configurado; não testado.
- 1M context / visão / direct Hermes↔Erika: não testados.
- Gemma local: não baixado; os runs da monografia são Kaggle/T4/`omni_worker`.
- Config viva não alterada; valores atuais documentados para decisão futura.