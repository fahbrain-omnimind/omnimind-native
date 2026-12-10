# Roteamento de modelos e testes de chaves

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
- Não foi encontrado na lista testada um ID "0.55B". As variantes que
  responderam foram `super-vl`, `:free`, `bolt-e4b`, `bolt-e4b:free`,
  `lightning-30b-a3b` e `lightning-30b-a3b:free`; se você quis dizer um
  modelo específico, informe o ID exato para testar.

Roteamento sugerido: free/tarefas leves → Nemotron `:free` ou variantes
menores; tarefas pesadas → Nemotron cheio/120B via NVIDIA; conta com crédito
uso geral → Solar Mini 4.5. Isso é uma sugestão, não uma promessa: medir
latência, custo e qualidade no seu workload.

## Acervo vetorizado/livros — pendente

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

Para baixar/investigar um acervo específico, preciso do repositório/URL exato
ou da confirmação de que é privado/local. Se for um diretório local, aponto
o `OMNIMIND_HF_DATA_DIR`/ingestão e faço o índice. Não baixei o corpus
proprietário de 900M+1B tokens sem autorização.

## Notas

- A rota opencode direta é o provedor (OpenRouter/NVIDIA); opencode é o CLI,
  não um proxy. Os testes acima usam a API direta.
- O `omnimind-hf` já está apontado para `/tmp/data/avmm/hg-public`; para um
  novo Parquet, ajustar `OMNIMIND_HF_DATA_DIR` e reconcile o MCP.
