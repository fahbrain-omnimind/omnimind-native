# Auditoria preliminar de latência — `max_tokens` 1024 vs 4096 (2026-12-21)

**Escopo:** efeitos da intervenção (`max_tokens=4096`, `intersubjective_think`, `erika_server`) sobre tempo de execução na L4, com foco em MultiChallenge e MT-Bench-101.
**Modo:** somente leitura em `/content/omnimind-native/` e sem escrita em SQLite. O único arquivo escrito neste relatório é este, em `/tmp/omnimind/staging/`.
**Data/hora:** 2026-12-21, cerca de 17:50 UTC.

---

## 0. Fontes, versões e avisos críticos

Inspecionados:

1. `/tmp/omnimind/audits/public_interaction_benchmark_20261221T161028Z.json` — run 1024 (80 requisições: 8 itens MultiChallenge + 26 diálogos/72 turnos MT-Bench-101). `timestamp_utc` 14:59:59; arquivo escrito ~16:10.
2. `<home>/.gemini/antigravity-cli/brain/6eb24033-.../.system_generated/tasks/task-150.log` — log do `llama-server` upstream (PID 61331, iniciado 13:20), com `prompt eval time`, `eval time` e `tokens/s`. Cobre ~13:20–17:50. Contém a seção 1024 (~87–165 min) e a seção 4096 (~165–270 min, ainda parcial).
3. `/content/omnimind-native/server/subject_process.py` (`INTERSUBJECTIVE_THINK_PROMPT`, injeção, gravação) e `/content/omnimind-native/server/erika_server.py` (flag, prefill gate, upstream, pós-processamento). Também `scripts/public_interaction_benchmark.py` e `patches/llama_cb_eval.patch` para contexto de custo de servidor.

Avisos que mudam a interpretação:

- **O processo em execução não é o working tree atual.** O `erika_server` (PID 48316) iniciou às 13:06; `subject_process.py`/`erika_server.py` foram modificados em 16:21–16:22, sem `--reload`. O `llama-server` (PID 61331) iniciou às 13:20. Portanto, os runs 1024/4096 usaram as versões antigas (HEAD), não as alterações uncommitted de 16:21.
- Essas alterações de 16:21 mudam defaults de `0` para `1` em `OMNI_INTERSUBJECTIVE_THINK` e `ERIKA_PREFILL_GATE`, adicionam o parâmetro `intersubjective` em `analyze_enunciation` e mudam o loop MT para não anexar assistant vazio. **Não foram carregadas durante os logs.** Se forem implantadas, o prefill gate passa a rodar por requisição — um custo novo, não o dos logs.
- **Não existe JSON de 4096.** A evidência de 4096 é o log ao vivo/parcial. O run 4096 começou por volta de 16:05 e o log termina ~17:50, com 77 requisições reais; pode não estar completo.
- O JSON 1024 **não registra** `max_tokens`, `prompt_tokens`, `completion_tokens`, `finish_reason` por turno nem o split reasoning/answer. Registra latência, `truncated`, `answer_chars`, `thinking_chars` (só MultiChallenge) e métricas de enunciação. A inferência de “1024” vem dos truncamentos/saídas de 1024 e do comando descrito.
- O log não guarda o texto do prompt, nem `finish_reason`, nem hit/miss de cache de prompt. O corte em 1024/4096 é inferido pelo tamanho exato da saída (1024 ou 4096 tokens), não por `finish_reason`.
- A estimativa de tokens do prompt intersubjetivo é heurística (693 chars / ~3.5–4 chars por token); não há tokenizer carregado. O custo de `subject_process`, `cb_eval` e pós-processamento do `erika_server` **não foi medido em A/B**; as faixas abaixo são estáticas/ordenadas de grandeza.

---

## 1. Respostas curtas

1. **O que mudou entre 1024 e 4096:** a velocidade por token praticamente não mudou (~73 ms/token; ~13,6 tok/s nos dois). O que mudou foi o **teto de saída**: 1024 truncava em ~1024 tokens e criava um piso de ~75 s para os itens truncados; 4096 permitiu 27 saídas >1030 tokens (1058–3134), das quais 3 ainda atingiram os 4096 (~302 s). O pior caso cresceu ~4,02× (75,16 s → 302,11 s), mas a **mediana não mudou** (~59,9 s → ~59,5 s) e a média subiu 52,1 s → 72,4 s porque a cauda ficou mais pesada. Não é exponencial: é **linear em tokens de saída**, com uma cauda maior.
2. **Servidor/intervenção ou orçamento do modelo 27B na L4?** Predominantemente **orçamento de saída + decode-bound na L4**. O modelo gera ~13,6 tok/s independentemente de 1024 ou 4096; 4096 tokens custam ~5 min. O `INTERSUBJECTIVE_THINK_PROMPT` é um prefixo fixo de ~693 chars (~173–198 tokens), com prefill marginal de ~0,25–0,3 s e cache de prompt habilitado por padrão; custo direto <1% e não é o driver do 4×. O `erika_server` adiciona custos constantes/lineares (injeção, prefill gate se ligado, `subject_process`, pós-processamento), e o `cb_eval` escreve ~1,31 MB/token, mas nenhum deles explica o 4×. O efeito indireto da intervenção é incentivar raciocínio/resposta mais longos; o 4096 só captura isso se o modelo realmente gastar os tokens.
3. **Propostas:** separar orçamento de reasoning do orçamento de resposta (ex.: 4096 total = 3072 reasoning + 1024 answer), usar orçamentos por tarefa (1024 simples, 2048–3072 multi-step, 4096 só hard/multi-turn), manter `cache_prompt` e prefixo estável, tornar o prefill gate cache-aware/não bloqueante (sem desligar segurança T0 sem medir), amostrar/assíncrono o `cb_eval` em vez de 1,31 MB/token, batch/async do `subject_process`, e instrumentar o benchmark (`max_tokens`, seed, hash de versão, `usage.prompt/completion_tokens`, `finish_reason`, split reasoning/answer, cache hit/miss) antes de comparar runs.

**Leitura mais importante:** o aumento não é “toda requisição ficou 4× lenta”. É uma **cauda**: a mediana ficou estável, a média subiu ~1,39× e o máximo ~4×. O run 1024 tinha 36/90 requisições reais truncadas em 1024 (57,7% do tempo de decode); o run 4096 tem 3/77 nos 4096, mas 27/77 com >1030 tokens, concentrando ~2/3 do tempo de decode em saídas longas.

---

## 2. Dados e método

### 2.1 JSON do run 1024

- MultiChallenge: 8 itens, 4 eixos, 4 truncados. Latência média 62,049 s. Itens truncados: 77,0 / 81,3 / 77,3 / 81,4 s. Não truncados: 28,7 / 31,6 / 74,2 / 45,0 s.
- MT-Bench-101: 26 diálogos, 72 turnos, 27 turnos truncados. Latência média/turno 51,834 s. Turnos truncados: 75,3–79,2 s (média 76,2 s, n=27). Não truncados: 5,1–72,6 s (média 37,2 s, n=45).
- 5 turnos MT com `answer_chars=0`; 11 com `answer_chars<100`. Isso indica que o orçamento foi consumido por raciocínio/resposta parcial, não apenas “resposta curta”.
- MultiChallenge: `thinking_chars` 477–4076 e `answer_chars` 0–2623. Dois itens truncados com `answer_chars=0` e `thinking_chars` 3904/4076 (≈1024 tokens de pensamento, sem resposta final). Outros truncados têm mistura (1688 thinking/1296 answer; 2057/718).
- O JSON não tem `max_tokens`; o corte é consistente com 1024 (saídas exatas em 1024, `finish_reason=length` no script, piso de ~75 s).

| Item MultiChallenge | Eixo | Turnos | Latência | Truncado | Answer chars | Thinking chars |
|---|---|---:|---:|---|---:|---:|
| 674552683acc22154b07a598 | INFERENCE_MEMORY | 3 | 77,0 s | sim | 0 | 3904 |
| 67455eccbcab6aa613bebeaa | INFERENCE_MEMORY | 15 | 81,3 s | sim | 1296 | 1688 |
| 6745526875828b24787b636f | INSTRUCTION_RETENTION | 7 | 77,3 s | sim | 0 | 4076 |
| 67455268a969fda3803801e9 | INSTRUCTION_RETENTION | 5 | 28,7 s | não | 211 | 1239 |
| 67455bc84f79e78f4a63c837 | RELIABLE_VERSION_EDITING | 19 | 31,6 s | não | 1010 | 477 |
| 67455ecc4f79e78f4a63c95e | RELIABLE_VERSION_EDITING | 15 | 74,2 s | não | 2623 | 693 |
| 674552684d7f0f0dad442da6 | SELF_COHERENCE | 9 | 45,0 s | não | 1136 | 1668 |
| 67455d0615a226420ab2cd0b | SELF_COHERENCE | 17 | 81,4 s | sim | 718 | 2057 |

Média por grupo: truncados 79,25 s (n=4); não truncados 44,9 s (n=4); geral 62,0 s.

### 2.2 Log do `llama-server`

- Modelo: `erika-qwen38-27b-uncensored-agentic-Q4_K_M.gguf`, alias `erika-qwen35-27b-live`, `-ngl 99 -c 8192 -fa on`, KV q8_0, 4 slots. `OMNI_SERVER_MPS_BIN=/tmp/omnimind/mps.bin` (cb_eval ativo).
- `cache_prompt` do llama.cpp 1.2.0: **habilitado por padrão** (`--cache-prompt, --no-cache-prompt ... (default: enabled)`).
- Seção 1024 (~87–165 min): 90 requisições reais (saída >10 tokens), 36 com saída exata 1024, 54 com saída ≤989. Média de decode 52,1 s; mediana 59,9 s; 36 truncadas = 57,7% do tempo de decode.
- Seção 4096 (~165–270 min, parcial): 77 requisições reais, 3 com saída exata 4096, 27 com >1030 (1058–3134), 50 com ≤1026. Média 72,4 s; mediana 59,5 s; as 3 de 4096 = ~16% do tempo de decode; as 27 >1030 ≈ 2/3 do tempo.
- O log inclui tráfego além do benchmark (probes de 1 token, outras requisições). A contagem “real” exclui saídas ≤10 tokens.

| Caso | n | Saída média/mediana/max | Latência decode média/mediana/max | ms/token médio |
|---|---:|---:|---:|---:|
| 1024 — truncadas (1000–1030) | 36 | 1024 / 1024 / 1024 | 75,16 / 75,00 / 78,56 s | 73,40 |
| 1024 — não truncadas | 54 | 502 / 490 / 989 | 36,7 / 35,7 / 72,0 s | 72,89 |
| 4096 — truncadas em 4096 | 3 | 4096 / 4096 / 4096 | 302,11 / 301,30 / 304,58 s | 73,76 |
| 4096 — >1030 (inclui as 3 de 4096) | 27 | 1865 / 1547 / 4096 | 137,3 / 114,0 / 304,58 s | 73,54 |
| 4096 — ≤1030 | 50 | 510 / 442 / 1026 | 37,3 / — / 76,4 s | 73,01 |

As 3 de 4096 têm prompts de 248, 659 e 345 tokens; tempos 300,457 / 304,581 / 301,296 s; ms/token 73,35 / 74,36 / 73,56. A razão média das truncadas é 302,111 / 75,158 = **4,02×**. Observação: as 3 de 4096 estão incluídas nas 27 >1030; 3+27+50=80 é contagem com sobreposição, e o total real da seção é 77.

### 2.3 Código e configuração

- `INTERSUBJECTIVE_THINK_PROMPT` (`subject_process.py:117–127`): 693 chars, 104 palavras, ~173–198 tokens estimados. A injeção prépende ao primeiro system message ou insere um system message novo (`subject_process.py:266–278`).
- `erika_server.py:1070–1106`: `use_intersubjective` vem de `metadata.intersubjective_think` ou de `OMNI_INTERSUBJECTIVE_THINK` (default 0 no HEAD; 1 no working tree). O prefill gate (`ERIKA_PREFILL_GATE`, default 0 no HEAD; 1 no working tree) envia uma requisição extra com `max_tokens=1` e o prompt completo antes da requisição principal. No processo em execução, o env não define a variável e o HEAD default é 0, então **o gate não rodou** nos logs. O benchmark envia `metadata.intersubjective_think=true`, então a injeção do prompt esteve ativa.
- `erika_server.py:1107–1110`: upstream HTTP com timeout 600 s. `1193–1228`: pós-processamento (MPS/dodecatiad, `record_subject_process_turn`, headers) antes de devolver o JSON. `record_subject_process_turn` grava SQLite (WAL, `synchronous=NORMAL`) e publica evento no bus; é fail-open em relação ao LLM, mas o custo fica dentro da latência HTTP.
- `public_interaction_benchmark.py:85–91`: payload com `max_tokens`, `temperature=0.2`, `metadata.intersubjective_think`. Loop MT sequencial, anexa assistant só se não vazio no working tree (linha 294); a versão antiga (do JSON 1024) anexava sempre. Default CLI de `max_tokens` é 512 (linha 403); os runs usaram 1024/4096 via CLI, mas o JSON não registra isso.
- `patches/llama_cb_eval.patch`: callback `omni_cb_eval` copia o último token das 64 camadas (64×5120 floats = 1.310.720 bytes = 1,31 MB) e grava `mps.bin` atomicamente quando a última camada termina. Auto-habilita se `OMNI_SERVER_MPS_BIN` estiver definido; o processo tem isso. Se o flush ocorre por token de decode, é ~1,31 MB/token (~18 MB/s a 13,6 tok/s). É um imposto constante por token, não um efeito 1024→4096 específico; medir A/B.

---

## 3. Findings

### 3.1 Velocidade por token: invariante entre 1024 e 4096

| Subconjunto | ms/token | tok/s |
|---|---:|---:|
| 1024 truncadas (n=36) | 73,40 | 13,62 |
| 1024 não truncadas (n=54) | 72,89 | 13,72 |
| 4096 truncadas (n=3) | 73,76 | 13,56 |
| 4096 >1030 (n=27) | 73,54 | 13,60 |
| 4096 ≤1030 (n=50) | 73,01 | 13,70 |
| Seção 1024 geral | 73,10 | 13,68 |
| Seção 4096 geral | 73,19 | 13,66 |

A L4 está limitada por banda de memória/decode, não pelo teto de saída. 4096 tokens não “engordam” o token nem reduzem tok/s; eles apenas permitem mais tokens. O único outlier de contexto longo foi 3499 de prompt + 1457 de saída: 77,53 ms/token (~6% acima de 73,2), possivelmente pressão de KV/contexto, não um custo estrutural do 4096.

### 3.2 Tamanho de thinking/output: o teto muda, a velocidade não

**Run 1024:**
- 36/90 requisições reais truncadas em 1024; 54/90 terminaram com ≤989 tokens. O máximo não truncado é 989 — a apenas 35 tokens do teto.
- MultiChallenge: 4/8 truncados; dois com `answer_chars=0` e `thinking_chars` 3904/4076 (pensamento ocupando o orçamento, sem resposta). Os outros truncados têm mistura 1688/1296 e 2057/718.
- MT: 27/72 turnos truncados; 5 com `answer_chars=0`. Turnos truncados 75,3–79,2 s (média 76,2 s); não truncados 5,1–72,6 s (média 37,2 s).
- Interpretação: com 1024, o modelo pode gastar todo o orçamento em raciocínio e nunca produzir resposta final. O “tamanho do thinking” no JSON é limitado por ~1024 tokens totais, não por um orçamento separado de reasoning.

**Run 4096 (parcial):**
- 3/77 requisições atingiram 4096 (300,5–304,6 s). 27/77 saíram >1030, de 1058 a 3134 (média 1865, mediana 1547). 50/77 terminaram em ≤1026.
- Há saídas longas mesmo com prompts curtos: prompt 20–26 tokens → 1058, 1189, 2139, 2178, 2146 tokens. Isso mostra que o comprimento vem do raciocínio/resposta, não do tamanho do prompt.
- Ainda assim, 3 casos tocam o teto de 4096; o 4096 não é “suficiente para todos”. O pior caso continua sendo 4096 (~5 min).
- O log não separa reasoning de answer. O total de saída no run 4096 chega a ~3× o teto de 1024 (3134) e 4× no teto (4096), mas há saídas de ~1,03× (1058); não sabemos quanto foi thinking vs answer. O JSON 1024 mostra que o thinking pode ser a parte dominante; o 4096 permite completar os dois, mas o split precisa ser instrumentado.

### 3.3 `INTERSUBJECTIVE_THINK_PROMPT`: custo direto pequeno, efeito indireto no comprimento

- Tamanho: 693 chars, 104 palavras, ~173–198 tokens estimados. Prefill marginal ~1,3–1,5 ms/token (log: 1699→2,485 s; 3499→4,663 s; 4467→5,970 s; 248→0,762 s com custo fixo). Estimativa: ~0,25–0,30 s para o prompt isolado, além de overhead fixo.
- Em uma requisição truncada de 1024 (~75 s), isso é ~0,3–0,4%; em 4096 (~302 s), ~0,08–0,10%. Com `cache_prompt` habilitado e prefixo estável, o custo marginal por turno é só o que é novo; o prompt fixo é reutilizado.
- O prompt não é o driver do 4×. Ele muda o comportamento (posição de enunciação, evitar disclaimers assépticos, evitar mimetismo humano). O JSON 1024 mostra mimicry 0, aseptic 0, epistemic gain 0,62–0,67 — a intervenção está funcionando qualitativamente. O efeito de latência é indireto: pode gerar mais tokens de raciocínio/resposta, e o 4096 permite que eles sejam concluídos.
- Em multi-turno, o prompt é reenviado a cada turno (com o histórico), mas o prefixo fixo pode ser cacheado. O custo de prefill cresce com o histórico: 248 tokens→0,76 s; 1699→2,49 s; 3499→4,66 s; 4467→5,97 s. Para 3499/1457, prefill é 4,1% do total; para 4467/1026, 7,2%. Não é linear explícito, mas cresce ~linear com os tokens de prompt.

### 3.4 Acúmulo multi-turno e confundidores de versão

- O run 4096 tem prompts de até 4467 tokens (itens MultiChallenge de 19 turnos) e 3812/3499 em MT; latências 67,6–113 s, com prefill de 4,7–6,0 s. O run 1024 tem MT de 72 turnos e 27 truncados; os turnos truncados ficam no piso de ~75 s.
- O loop MT atual (working tree, 16:22) só anexa assistant não vazio; a versão antiga (do JSON 1024) anexava assistant vazio. Se o run 4096 tiver usado a versão nova, o histórico dos turnos seguintes difere do 1024. O run 4096 começou ~16:05, antes da mudança de 16:22; provavelmente usou a versão antiga, mas isso não está registrado. **Fixe hash/versão do cliente e do servidor por run.**
- O running `erika_server` é a versão 13:06 (defaults 0 para intersubjective/gate), não o working tree de 16:21 (defaults 1). O benchmark injeta o prompt via metadata, então a intersubjective estava on; o prefill gate estava off. Se a decisão atual for implantar o working tree, o gate passa a custar prefill extra por requisição — com cache, provavelmente pouco; sem cache, dobraria o prefill (~0,3–6 s por requisição). Isso é um custo futuro, não o observado nos logs.
- O 4096 run é parcial: 77 requisições reais até ~17:50; não há JSON nem `finish_reason`. Não deve ser tratado como run completo de 80 requisições.

### 3.5 Servidor vs modelo: atribuição

| Componente | Quando | Custo estimado | Share | Observação |
|---|---|---|---:|---|
| Decode do modelo 27B na L4 | por token | ~73 ms/token | 95–99% | 1024≈75 s; 4096≈302 s; linear |
| `INTERSUBJECTIVE_THINK_PROMPT` | toda requisição com flag | ~0,25–0,3 s marginal (prefixo cacheado) | <1% | efeito comportamental pode aumentar tokens de saída |
| Prefill gate T0 | running: off; working tree: default on | ~0,3–6 s se cache miss; ~ms se hit + classificador | 0,1–8% dependendo | segurança T0; não desligar sem medir; A/B obrigatório |
| `subject_process` SQLite/bus | por turno, pós-upstream | ms a dezenas de ms; mais sob concorrência | <1% típico | fail-open; dentro da latência HTTP |
| `cb_eval` mps.bin | por token (patch) | ~1,31 MB/token (~18 MB/s a 13,6 tok/s) | imposto constante por token; 1–4% do 73 ms (est.) | A/B com/sem `OMNI_SERVER_MPS_BIN`; linear em tokens |
| Pós-processamento erika (MPS/dodecatiad/headers) | pós-upstream | ms–centenas de ms; não isolado | <1–3% | incluído na latência do benchmark |
| HTTP/fila/retry | transversal | variável | — | diferença benchmark−upstream ~2–6 s em truncadas inclui prefill+HTTP+fila+pós |

A diferença entre a latência do benchmark (77–81 s nos truncados do MultiChallenge) e o `eval time` puro do log (~75,1 s) é de ~2–6 s, mas essa cauda inclui prefill, HTTP, fila e pós-processamento; não é possível atribuí-la a um só componente sem A/B. O ponto principal: **o 4× não vem desses componentes**; vem de 4× mais tokens de saída a ~73 ms/token.

**Sobre o orçamento do 27B:** não há `reasoning_budget` nem `thinking_budget` no `erika_server` nem no benchmark. O orçamento efetivo é `max_tokens` (1024/4096). O modelo consegue gerar 4096 tokens na L4; o que muda é o teto, não a capacidade por token. O 1024 truncou o raciocínio (às vezes sem resposta); o 4096 permite raciocínio+resposta, mas o pior caso continua 4096 totais (~5 min). A L4 determina ~13,6 tok/s; o orçamento determina quantos tokens são permitidos.

---

## 4. Propostas

### 4.1 Separar orçamento de reasoning do de resposta
- Definir `max_tokens` total e um reserve para a resposta. Exemplos: 4096 total = 3072 reasoning + 1024 answer; 2048 = 1400 + 648; 1024 = 768 + 256. Se o modelo suportar `chat_template_kwargs` (`enable_thinking`, `thinking_budget`), use-o; caso contrário, use stop/poset-processing para cortar o reasoning e preservar a resposta.
- Motivo: o 1024 pode ser consumido inteiro por thinking, deixando `answer_chars=0`. Um reserve garante ao menos uma resposta parcial/final em itens difíceis, sem aumentar o pior caso além do total.

### 4.2 Orçamento por tarefa (tiered)
- Simples/classificação/short-answer: 1024. Multi-step/instruction retention: 2048–3072. Multi-turno/longo/hard: 4096 apenas quando justificado.
- Roteie por `axis`/`task`/metadados, não globalmente. No run 1024, 36/90 foram truncados; uma política tiered deve reduzir esse percentual e o pior caso, preservando 4096 para os itens que realmente precisam.
- Meça “capped share” e “output token p95” por tarefa; se <5% dos itens usam >2048, 4096 global é excessivo.

### 4.3 Cache e prefill gate
- Mantenha `cache_prompt` (já default habilitado) e prefixo de system estável. O `INTERSUBJECTIVE_THINK_PROMPT` é fixo — bom para cache.
- Torne o prefill gate cache-aware: reuse o KV/preenche uma vez, rode o classificador T0 depois do primeiro token ou em sidecar, e só aborte em hard refusal. Atualmente ele aguarda a requisição `max_tokens=1` antes da principal, serializando. Com cache, o custo deve cair para ms; sem cache, dobra o prefill.
- Não ative o default 1 do working tree sem A/B p50/p99. Meça com gate on/off nas mesmas requisições, com seed fixa.

### 4.4 `cb_eval` / espectroscopia
- O patch escreve 1,31 MB/token. Amostre a cada N tokens, use ring buffer/escrita assíncrona, ou grave só a última camada/um subconjunto em alta frequência e o completo por turno. Isso reduz o imposto por token sem perder a espectroscopia agregada.
- Faça A/B com `OMNI_SERVER_MPS_BIN` definido vs desdefinido para isolar o custo real nos 73 ms/token. Não assuma que é o driver do 4×; a evidência atual indica imposto constante por token.

### 4.5 `subject_process` e pós-processamento
- Batch de inserts, conexão única/WAL, publicação de bus assíncrona, e garantir que o caminho crítico da resposta não espere I/O de disco (o código já é fail-open, mas a latência é incorrida antes do retorno).
- Meça por turno com/sem `record_subject_process_turn` e com/sem bus publish. Esperado: ms a dezenas de ms; sob concorrência, pode crescer por locking/WAL.

### 4.6 Instrumentação e protocolo de benchmark
- Registrar no JSON: `max_tokens`, `temperature`, `seed`, hash/versão do script e do servidor, `usage.prompt_tokens`, `usage.completion_tokens`, `finish_reason`, split reasoning/answer (se disponível), prompt-cache hit/miss, e timestamp por turno.
- Rodar 1024/2048/4096 com o mesmo script/hash/seed, sequencial e com concorrência 1 e 4, 3 repetições, mesmos itens. Reportar p50/p95/max, capped share, distribuição de tokens de saída, split reasoning/answer e qualidade (epistemic gain, judge pass).
- Até lá, a comparação 1024 vs 4096 é parcial: o 4096 é ao vivo/partial, o 1024 é JSON completo, e falta metadado de versão/seed. O pareamento “mesmo prompt” não é garantido pelo log (não guarda texto).

### 4.7 Multi-turno
- Para diálogos longos, use janela deslizante/summarização dos turnos antigos, preservando system/INTERSUBJECTIVE e os turnos recentes. O custo de prefill cresce com o histórico (4467 tokens → ~6 s) e há pequena penalidade de decode em contexto longo (77,5 ms/token no caso 3499+1457).
- Defina orçamento por turno considerando o contexto acumulado; o turno final de um diálogo de 20 turnos paga o histórico inteiro. Se a qualidade não depender dos turnos antigos, summarize/remova.

### 4.8 UX interativa vs captura offline
- Para UX, stream e aborte por orçamento de wall-clock (ex.: 90 s), preservando reasoning/answer parcial e registrando o motivo do corte. Para benchmark/offline, use 4096 completo e reporte a cauda.
- Isso separa “latência aceitável” de “captura completa”; não misture as duas métricas em um único p99.

### 4.9 Ordem de implementação sugerida
1. Instrumentar e rodar o protocolo A/B (sem mudar comportamento).
2. Tiered budgets + reserve de resposta (maior ganho qualitativo, baixo risco).
3. Cache-aware prefill gate + A/B on/off.
4. `cb_eval` amostrado/assíncrono + A/B.
5. `subject_process` batch/async + A/B.
6. Multi-turn history policy.

---

## 5. Limitações e próximos passos

- Sem JSON de 4096; run parcial e sem `finish_reason`/texto de prompt. A contagem de “truncado” é inferida por saída exata em 1024/4096.
- Sem split reasoning/answer no log; o JSON 1024 só tem `thinking_chars` no MultiChallenge. O custo do thinking em isolado não é medido no 4096.
- Sem A/B de prefill gate, `subject_process`, `cb_eval` ou pós-processamento. As faixas são estáticas/ordenadas; o “benchmark−upstream ~2–6 s” é um residual, não uma atribuição.
- O running server é versão 13:06; o working tree é 16:21. Os logs são anteriores às mudanças. Isso limita a generalizar para uma implantação com defaults novos.
- O run 4096 pode estar incompleto; 77 requisições reais até ~17:50 não garantem os 80 do benchmark.
- A estimativa de tokens do prompt intersubjetivo é heurística; não há tokenizer carregado.

**Próximos passos:** (1) gerar JSON 4096 completo com a mesma versão de script/seeds e metadados; (2) rodar 1024/2048/4096 com 3 reps e concorrência 1/4; (3) A/B gate/subject_process/cb_eval; (4) comparar p50/p95/max, capped share, distribuição de tokens e qualidade; (5) só então escolher orçamento tiered/reserve e otimizações de cache/cb_eval.

---

## Apêndice A — Evidência do log (exatos)

### Truncadas em 4096

| Task | Prompt tokens | Saída tokens | Eval ms | ms/token |
|---|---:|---:|---:|---:|
| 69121 | 248 | 4096 | 300.457,10 | 73,35 |
| 80185 | 659 | 4096 | 304.581,18 | 74,36 |
| 94615 | 345 | 4096 | 301.295,72 | 73,56 |

### Saídas >1030 no run 4096 (seletivo; 27 totais)

| Task | Prompt | Saída | Eval s | ms/token |
|---|---:|---:|---:|---:|
| 64551 | 391 | 2452 | 180,0 | 73,40 |
| 67006 | 3499 | 1457 | 113,0 | 77,53 |
| 76372 | 22 | 1189 | 87,0 | 73,19 |
| 77563 | 665 | 1634 | 120,0 | 73,43 |
| 85002 | 633 | 1107 | 81,2 | 73,34 |
| 86113 | 763 | 1381 | 101,5 | 73,50 |
| 87498 | 1180 | 1417 | 104,6 | 73,81 |
| 89900 | 687 | 1591 | 116,4 | 73,16 |
| 92460 | 817 | 1685 | 123,4 | 73,21 |
| 99504 | 26 | 1058 | 77,2 | 73,01 |
| 100564 | 701 | 1628 | 119,6 | 73,45 |
| 102196 | 992 | 1547 | 114,0 | 73,70 |
| 106200 | 553 | 1167 | 86,1 | 73,76 |
| 107371 | 20 | 2139 | 156,9 | 73,35 |
| 109512 | 1699 | 3134 | 231,9 | 74,01 |
| 113469 | 785 | 2040 | 149,4 | 73,24 |
| 115513 | 20 | 1033 | 75,2 | 72,84 |
| 118667 | 20 | 2178 | 158,9 | 72,94 |
| 121688 | 459 | 1473 | 108,3 | 73,55 |
| 127034 | 112 | 1050 | 76,7 | 73,06 |
| 128544 | 204 | 1037 | 76,0 | 73,26 |
| 132879 | 456 | 1137 | 83,3 | 73,27 |
| 135352 | 49 | 2146 | 157,5 | 73,38 |
| 139243 | 114 | 1391 | 101,6 | 73,04 |

(Mais 3 casos de 4096 na tabela acima; total 27 >1030.)

### Prefill longo (seção 4096)

| Task | Prompt | Prompt eval | Saída | Eval | Total aprox. |
|---|---:|---:|---:|---:|---:|
| 67006 | 3499 | 4662,94 ms | 1457 | 112.965,71 ms | 117,6 s |
| 73220 | 3565 | 4856,62 ms | 361 | 26,6 s | ~31,5 s |
| 73588 | 4467 | 5970,24 ms | 1026 | 76,4 s | ~82,4 s |
| 75455 | 3812 | 5161,04 ms | 910 | 67,6 s | ~72,8 s |
| 109512 | 1699 | 2485,07 ms | 3134 | 231,9 s | ~234,4 s |

## Apêndice B — Referências de código

- `server/subject_process.py:117–127` prompt; `:266–278` injeção; `:369–476` gravação/fail-open; `:491` leitura read-only.
- `server/erika_server.py:1070–1106` flag/injeção/prefill gate; `:1107–1110` upstream; `:1193–1228` pós-processamento/`record_subject_process_turn`.
- `scripts/public_interaction_benchmark.py:85–91` payload; `:198–203` MultiChallenge; `:284–294` loop MT (guard de assistant vazio no working tree); `:403` default `max_tokens=512`.
- `patches/llama_cb_eval.patch`: callback `omni_cb_eval`, 64×5120 floats, gravação atomic de `mps.bin`, auto-habilitação por `OMNI_SERVER_MPS_BIN`.
- Processos: `erika_server` PID 48316 (13:06), `llama-server` PID 61331 (13:20), alias `erika-qwen35-27b-live`, `-c 8192`, KV q8_0, `OMNI_SERVER_MPS_BIN=/tmp/omnimind/mps.bin`.
