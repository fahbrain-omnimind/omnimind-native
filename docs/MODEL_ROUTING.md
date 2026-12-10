# Roteamento de modelos e testes de chaves

> **STATUS: BASE / RASCUNHO — não finalizado.** A matriz e a descoberta são
> base para decisão; não é promessa de disponibilidade ou preço.

**Data:** 2026-12-10
**Ambiente:** OpenRouter API e NVIDIA API, chamadas diretas a
`/v1/chat/completions`; nenhum valor de chave foi registrado.
**Método:** prompts curtos, `max_tokens` pequeno, registro de status,
tokens e conteúdo final. Nemotron é modelo de raciocínio: o campo `content`
é a resposta final; `reasoning`/`reasoning_content` é a cadeia. Os tokens de
raciocínio contam no uso, mas não na resposta final.

## Matriz de teste

| Chave | Modelo | Endpoint | Resultado | Observação |
|---|---|---|---|---|
| `OPENROUTER3_TOKEN` (free) | `nvidia/nemotron-3.5-super-vl:free` | OpenRouter | 200 | conteúdo OK; 270 tokens (221 de raciocínio) |
| `OPENROUTER3_TOKEN` (free) | `nvidia/nemotron-3.5-super-vl` | OpenRouter | 200 | conteúdo OK; 24 tokens |
| `OPENROUTER_TOKEN` (creditado) | `upstage/solar-mini-4-5` | OpenRouter | 200 | resposta "OK"; 56 tokens |
| `OPENROUTER_TOKEN` (creditado) | `nvidia/nemotron-3.5-super-vl` | OpenRouter | 200 | resposta em português; 205 tokens (157 de raciocínio) |
| `OPENROUTER_TOKEN` (creditado) | `nvidia/nemotron-3.5-super-vl-120b-a12b` | OpenRouter | 400 | "not a valid model ID" |
| `NVIDIA_API_KEY` | `nvidia/nemotron-3.5-super-vl-120b-a12b` | NVIDIA API | 200 | resposta em português; 266 tokens (219 de raciocínio) |

Leituras:

- A chave free acessa tanto `nemotron-3.5-super-vl:free` quanto o modelo
  cheio `nvidia/nemotron-3.5-super-vl` via OpenRouter.
- A chave creditada acessa Solar Mini 4.5 e o Nemotron 3.5 cheio via
  OpenRouter; o slug de 120B não é válido no OpenRouter, mas é válido na
  API da NVIDIA.
- Nemotron 3.5 é de raciocínio: para prompts curtos, a maior parte dos
  tokens pode ser raciocínio. Use `content`, não `reasoning`, para o texto
  entregue ao usuário.
- O ID 550B é `nvidia/nemotron-3-ultra-550b-a55b:free`, com contexto de
  1.000.000 tokens. Não é o mesmo slug de 120B; o 120B é válido na API da
  NVIDIA, mas não no OpenRouter.
- Nemotron 3.5 é de raciocínio: para prompts curtos, a maior parte dos
  tokens pode ser raciocínio. Use `content`, não `reasoning`, para o texto
  entregue ao usuário.

Roteamento sugerido: free/tarefas leves → Nemotron `:free` ou variantes
menores; tarefas pesadas → `nvidia/nemotron-3-ultra-550b-a55b:free` ou
120B via NVIDIA; conta com crédito uso geral → Solar Mini 4.5. Isso é uma
sugestão, não uma promessa: medir latência, custo e qualidade no seu
workload.

## Descoberta dinâmica (não fixar modelo a priori)

`python3 scripts/list_free_models.py` consulta o catálogo completo do
OpenRouter e, com `NVIDIA_API_KEY`, o catálogo da NVIDIA. Ele não usa um
modelo fixo: lista todos os modelos, separa os gratuitos (preço prompt e
completion iguais a zero) e produz uma lista "preferida" só como heurística
(de contexto/raciocínio/tool/vision). A lista completa é a autoridade; a
preferida é conveniência.

Snapshot de 2026-12-10: 438 modelos no OpenRouter, 14 gratuitos, 33 na
NVIDIA. Os 14 gratuitos foram:

- `nvidia/nemotron-3-ultra-550b-a55b:free` (550B, 1M)
- `nvidia/nemotron-3.5-super-vl:free` (1M)
- `nvidia/nemotron-3.5-lightning:free` (1M)
- `nvidia/nemotron-3-nano-omni-30b-a3b-reasoning:free` (256k)
- `meta/muse-ember-1.1:free` (1M)
- `google/lyria-3-pro-preview` / `google/lyria-3-clip-preview` (1M, música)
- `scaledown/toolcall:free` (1M, tool use)
- `google/gemma-4-26b-a4b-it:free` / `google/gemma-4-31b-it:free` (262k)
- `liquid/lfm-3-1.7b:free` (262k)
- `recursive/flint-v1.1:free` / `~recursive/flint-latest:free` (262k)
- `openrouter/free` (200k, roteador)

Preço atual do Solar Mini 4.5 na listagem do OpenRouter: prompt
`0.00000001` e completion `0.00000004` por token — US$ 0,01/M de entrada e
US$ 0,04/M de saída. O valor "0,06" que você citou pode ser de outro painel,
plano ou inclusão; a fonte usada aqui são os metadados atualizados do
OpenRouter.
Rode o script de novo quando a disponibilidade/free rotation mudar; capacidade
em tempo real não vem garantida do catálogo.

Testes: `pytest -q tests/test_list_free_models.py`. A saída pode ser gerada
com `--json`/`--md` ou `--out-dir`.

## Acervo vetorizado/livros

`mathematics_neuro_engineer` não foi localizado em:

- o catálogo local de 63 datasets;
- a busca exata no Hugging Face;
- o hipergrafo/Parquet em `/tmp/data/avmm/hg-public`;
- `/content/hf_data`, que está vazio.

O catálogo tem `fabricioslv/encode-chip-seq-vetorizado` (embeddings Parquet,
genômica) — é o único coletor vetorizado local, e não é matemática/neuro
livros.

Candidatos mais próximos:

- `thefinalboss/fractus-datasets` (MIT): `neuro_code_math` (~900M tokens:
  coding/neuro-inspired/mathematics/algorithms, 40 tópicos de neurociência
  aplicada) e `neuro_paradigms_1b` (~1B tokens: 100 paradigmas). É corpus
  de texto em JSONL, não índice vetorial. Baixar um subconjunto/metadata só
  após confirmação; o total é grande.
- `BhinnekaAI/neumathwork-v1`: a página retorna 404 agora; pode ter sido
  renomeada/removida. Não usar como fonte até confirmar.
- `laion/academic-textbook-links`: catálogo de links para PDFs (matemática/
  neurociência), não os livros.

### Repositórios fornecidos (inventário 2026-12-10)

- `fabricioslv/omnimind-neuro-nano-01-12-parquets`: 7 entradas, 94.871.342
  bytes; os 6 arquivos foram baixados (chunks Parquet 56.402.228; FAISS
  37.225.005; duas sínteses; PROVENANCE/.gitattributes).
- `fabricioslv/omnimind-acervo-livros`: 34 entradas, 15.004.390.185 bytes
  (~15 GB). Apenas o manifesto SQLite (86.077.440 bytes) foi baixado para
  catálogo; o acervo de 15 GB não foi baixado. O manifesto lista 1.177
  documentos e 556.858 chunks; 84 documentos batem em termos de matemática,
  concentrados em `129_livros_fundamentais`, `180_obras_cientificas`,
  `lote2_papers_zenodo`, `lote4_bioelectronics` e `lote3_livros_datasets`.
- `fabricioslv/neuro-system-engineering-mathematics`: 896 arquivos,
  2.217.120.866 bytes (~2,2 GB). Foram baixados 32 arquivos de matemática,
  151.580.156 bytes (~152 MB): `graph_math`, `graphs_rich`,
  `manuscripts/livro_vfinal.md`, `processed/` (chunks/embeddings), os PDFs
  do Kaplan e do Kreyszig e um artigo ScienceDirect de matemática/IA.

Detalhes, seleção reprodutível e política público/privado estão em
`docs/HF_DATA_SELECTION.md`.

Para baixar/investigar um acervo específico, preciso do repositório/URL exato
ou da confirmação de que é privado/local. Se for um diretório local, aponto
o `OMNIMIND_HF_DATA_DIR`/ingestão e faço o índice. Não baixei o corpus
proprietário de 900M+1B tokens sem autorização.

## Notas

- A rota opencode direta é o provedor (OpenRouter/NVIDIA); opencode é o CLI,
  não um proxy. Os testes acima usam a API direta.
- O `omnimind-hf` já está apontado para `/tmp/data/avmm/hg-public`; para um
  novo Parquet, ajustar `OMNIMIND_HF_DATA_DIR` e reconcile o MCP.
