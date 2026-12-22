# Auditoria de Latência e Performance — OmniMind (Erika / L4)

**Data:** 2026-12-21T17:47:08Z
**Modo:** escrita apenas em staging — nenhum arquivo em `/content/omnimind-native/` foi alterado; nenhum serviço reiniciado/parado/iniciado (Bateria 5 mantida na GPU).
**Alvo:** explicar por que `max_tokens` 1024 -> 4096 aumentou significativamente o tempo de execução na L4.
**Entrada de referência:** `/tmp/omnimind/audits/public_interaction_benchmark_20261221T161028Z.json` (run `max_tokens=1024`, `intersubjective=true`, `max_per_category=2`).

---

## 1. Arquitetura relevante (leitura apenas)

- `server/erika_server.py`: plano de controle. Não roda GGUF. Faz proxy de `/v1/chat/completions` para um upstream `llama-server`/`llama.cpp` (`ERIKA_UPSTREAM_URL`, p.ex. Qwen3-8B na L4).
- `server/t0_prefill_gate.py`: gate T0 que lê `mps.bin` (via `OMNI_SERVER_MPS_BIN`) e classifica eixos.
- `server/subject_process.py`: `INTERSUBJECTIVE_THINK_PROMPT` (linha 117) é pré-pendido ao system message quando `intersubjective_think` está ativo (default ON via `OMNI_INTERSUBJECTIVE_THINK=1`).
- `patches/llama_cb_eval.patch`: patch de `llama.cpp` que instala `cb_eval` quando `OMNI_SERVER_MPS_BIN` está definido.

---

## 2. Fluxo de uma requisição (erika_server.py:chat_completions)

1. `classify_chat_body(body)` — policy de conteúdo.
2. `sp.inject_intersubjective_prompt(body)` se `use_intersubjective` (default true) — acrescenta o prompt de enunciação ao system message (custo fixo: ~300 tokens de system extra por requisição).
3. **Prefill gate** (erika_server.py:1076-1106): se `ERIKA_PREFILL_GATE=1` (default) e `max_tokens > 1`, faz uma **chamada extra ao upstream com `max_tokens=1, stream=False`** antes da chamada real. Overhead fixo por requisição (1 token de prefill), não escala com `max_tokens`.
4. Chamada principal ao upstream com `timeout=600.0` — aqui ocorre toda a inferência (prefill do contexto + decode de até `max_tokens` tokens). É dentro do upstream que o `cb_eval` do patch roda.
5. Pós-processamento no servidor: carrega NPZ/`mps.bin` (`hc.load_mps_bin`), `mps_bond_curve`, `layer_band_profile`, `compute_dodecatiad_v2`, `discharge_turn`, `sp.record_subject_process_turn`. Custo O(layers × hidden_dim), **constante por resposta** (não escala com `max_tokens`).

---

## 3. O que o `cb_eval` faz (patches/llama_cb_eval.patch)

Instalado apenas se `OMNI_SERVER_MPS_BIN` estiver definido (common_context_params_to_llama, linha 147-157).

`omni_cb_eval` é um callback do ggml executado **por token gerado** nos tensores `l_out-*`:

- Lê o hidden state do **último token** de cada camada via `ggml_backend_tensor_get` (cópia device->host de `hidden_dim` floats por camada).
- Aplica steering opcional (`OMNI_SERVER_STEER_BIN`).
- Acumula camadas; quando a camada mais alta observada é concluída, **reescreve por inteiro `mps.bin`** (n_layers × hidden_dim × 4 bytes) + `.meta` via `std::filesystem::rename` (atomic). Isso acontece **em cada token** após as camadas se estabilizarem.

**Consequência direta:** o `cb_eval` adiciona I/O de disco em **cada token decodificado**, não apenas no prefill. Para Qwen3-8B (32 camadas, hidden 4096): mps.bin ≈ 32 × 4096 × 4 B ≈ 512 KB reescrito a cada token. Em 4096 tokens são ~2 GB de writes de `mps.bin` vs ~512 MB em 1024 tokens.

---

## 4. Dados do run 1024 (referência)

Arquivo: `public_interaction_benchmark_20261221T161028Z.json` (max_tokens=1024, intersubjective=true).

| Métrica | mtbench101 | multichallenge |
|---|---|---|
| Itens/diálogos | 26 diálogos, 72 turnos | 8 itens |
| Latência média/turno | 51.833 s | 62.049 s |
| Turnos truncados (length) | 27 / 72 | 4 / 8 |
| `chi_eff` | null (todos) | null (todos) |
| `mesh_loss` | 0.1736 (constante) | 0.1736 (constante) |

Padrão recorrente nos turnos: `"truncated": true` + `"answer_chars": 0` + `"thinking_chars` alto (3904, 4076, 2057…). Interpretação: no modo thinking do Qwen3, o modelo gasta quase todo o orçamento de 1024 tokens no bloco `thinking` e atinge o `max_tokens` antes de produzir resposta (`finish_reason=length`). Muitos turnos retornam resposta vazia porque o token budget se esgotou no thinking.

Isso confirma: com `max_tokens=1024` o modelo já está no limite do orçamento de tokens; elevar para 4096 permite thinking mais longo e respostas mais longas — e cada token extra custa decode + cb_eval.

---

## 5. Por que 1024 -> 4096 aumenta o tempo (causalidade)

O aumento é **sublinear a linear**, **não exponencial**, com três componentes compostos:

### A. Tempo de decode do modelo — linear em `completion_tokens` (dominante)
Cada token gerado é uma passagem forward. Com 4096 vs 1024, o modelo pode produzir até ~4x mais tokens (thinking + resposta). Como os turnos 1024 já eram truncados com thinking alto, o salto para 4096 se traduz em thinking mais longo e respostas mais longas → ~linear no total de tokens gerados. Este é o maior bloco dos 50-80 s observados.

### B. Overhead do `cb_eval` (servidor/upstream, I/O) — linear em `completion_tokens`
`cb_eval` roda por token e reescreve `mps.bin` completo a cada token. 4096 tokens ≈ 4x as invocações do `cb_eval` e 4x os writes de `mps.bin` vs 1024. É overhead de I/O acima da inferência, no critical path do `llama.cpp`. Não é exponencial; cresce linearmente com a quantidade de tokens decodificados.

### C. Crescimento do contexto multi-turno — linear/sublinear por turno, composto
No MT-Bench-101 cada turno anexa a resposta do assistente a `messages`. Respostas mais longas (possíveis em 4096) fazem o contexto crescer mais rápido entre turnos. Como cada turno é uma requisição HTTP separada, o upstream re-preenche o contexto a cada turno: turn N em 4096 tem contexto maior que turn N em 1024. O custo de prefill cresce aproximadamente linearmente com o tamanho do contexto (KV cache amortece, mas não elimina a re-preenchida por requisição). Composto pelos turnos, contribui sublinear-linear.

### D. Bloco `thinking` (qualidade, não latência direta)
O `thinking` longo consume parte do orçamento de 4096. Não adiciona custo além dos tokens que gera, mas reduz os tokens disponíveis para a resposta final e pode manter `finish_reason=length` se o thinking sozinho consumir o budget. Afeta a qualidade/utilidade da resposta, não a latência além do próprio decode.

### E. Itens fixos (não explicam o salto 1024->4096)
- Prefill gate: 1 chamada extra fixa (max_tokens=1) por requisição.
- Intersubjectivo prompt: ~300 tokens de system fixos (custo fixo de prefill).
- Pós-processamento (discharge/dodecatiad/mps_bond_curve/record_subject_process): O(layers × hidden), constante por resposta.

---

## 6. Servidor vs modelo — de onde vem o tempo

| Componente | Escala com max_tokens? | Fatia no salto 1024->4096 |
|---|---|---|
| Decode (upstream llama.cpp, L4) | Sim — linear | Maior fatia (dominante) |
| `cb_eval` I/O (mps.bin por token) | Sim — linear | Fatia significativa, crescente |
| Prefill de contexto (multi-turno) | Sim — linear/sublinear | Moderado, composto pelos turnos |
| Prefill gate (max_tokens=1) | Não — fixo | Marginal, igual em ambos |
| Intersubjectivo prompt (system) | Não — fixo | Marginal, igual em ambos |
| Pós-proc. servidor (discharge/dodecatiad) | Não — fixo (O(layers×hidden)) | Marginal, igual em ambos |

**Conclusão:** a maior parte do aumento vem do **próprio modelo** (decode de até 4x mais tokens na L4), com uma parcela relevante e evitável vinda do **`cb_eval` do servidor/upstream** (I/O por token). O servidor (prefill gate, intersubjectivo, pós-proc.) adiciona um baseline fixo, mas não explica o salto.

### Nota de telemetria
`chi_eff` é `null` em todos os turnos do run 1024: o upstream não envia `telemetry.mps_layer` e/ou o `mps.bin` não está sendo lido para a telemetria da resposta. Isso significa que o `cb_eval` está escrevendo `mps.bin` (overhead de I/O ativo) mas seu conteúdo não está retornando espectroscopia útil por turno neste run — reforçando o argumento de reduzir a frequência do `cb_eval` sem perder a spectroscopia quando ela for realmente necessária.

---

## 7. Propostas concretas e seguras de otimização (sem perder espectroscopia `cb_eval` nem qualidade)

Todas são configuráveis (env/header) e não alteram pesos, quantização ou prompts de usuário.

1. **Reduzir a frequência do `cb_eval` para 1 a cada N tokens (ex.: 8 ou 16) ou apenas no último token/fim de geração.** O `mps.bin` continua sendo gravado com o estado completo das camadas (spectroscopia preservada), mas os writes de disco e as cópias device->host caem ~Nx. Seguro: o callback já acumula camadas em memória; basta gravar o buffer completo periodicamente.

2. **Gravar `mps.bin` uma única vez por requisição (no final da geração), em vez de a cada token.** Bufferizar as camadas em memória durante o decode e renomear o arquivo apenas ao terminar. Elimina quase todo o I/O per-token do `cb_eval` para gerações longas, mantendo o snapshot final. Spectroscopia final preservada.

3. **Tornar o `cb_eval` opt-in por requisição/header (além do env `OMNI_SERVER_MPS_BIN`).** Para turnos de benchmark onde a espectroscopia não é necessária, desligar o callback e evitar o overhead per-token totalmente.

4. **Ajustar o orçamento de thinking para não esgotar `max_tokens`.** No modo Qwen3 thinking, vincular `max_tokens` a um teto de thinking separado (ou limitar thinking) para que 4096 não seja consumido inteiro pelo `thinking`, deixando tokens para a resposta. Isso preserva qualidade sem inflar o decode desnecessariamente. Tradeoff: thinking mais curto pode reduzir profundidade de raciocínio em questões complexas — expor como parâmetro, não forçar.

5. **Reutilizar KV cache entre turnos multi-turno (se o upstream suportar).** Evita re-preencher o contexto inteiro a cada requisição HTTP, mitigando o crescimento linear do prefill por turno. Não afeta `max_tokens` diretamente, mas reduz latência de turnos avançados.

6. **Manter pós-processamento inalterado.** `discharge_turn`, `dodecatiad_v2`, `mps_bond_curve`, `load_mps_bin` são O(layers × hidden) e constantes por resposta; não são alvo do salto 1024->4096. Não tocar.

---

## 8. Resposta direta às perguntas

- **Exponencial ou sublinear/linear?** Sublinear a **linear** em `completion_tokens` + crescimento do contexto multi-turno + bloco `thinking`. Decode é linear nos tokens gerados; `cb_eval` é linear nos tokens (I/O por token); prefill de contexto cresce linearmente por turno. Não há evidência de comportamento exponencial (não há atenção quadrática sem KV cache que justifique isso nos tamanhos de contexto aqui, CTX_SIZE=8192).

- **Quanto vem do servidor vs modelo?** O aumento é majoritariamente do **próprio modelo** (decode de mais tokens na L4), com parcela significativa e evitável do **`cb_eval` do servidor/upstream** (I/O por token, `mps.bin`). Prefill gate, intersubjectivo e pós-proc. são overheads fixos, iguais em 1024 e 4096 — não explicam o salto.

- **Propostas seguras:** (1) `cb_eval` a cada N tokens ou só no fim; (2) gravar `mps.bin` uma vez por requisição; (3) `cb_eval` opt-in por requisição; (4) teto de thinking separado de `max_tokens`; (5) reuso de KV cache entre turnos; (6) pós-proc. intocado. Todas preservam a espectroscopia `cb_eval` quando ativada e a qualidade de resposta.
