# Relatório — CES completo N=10 (UPPER_BOUND) e amarração com dodecatiade_IIT

Data: 2026-12-23 (UTC)
Escopo: consolidar a execução CES completo N=10 / UPPER_BOUND com orçamento de 1800 s e 7 workers, comparar com as medições anteriores de 600 s (`bench_full.jsonl`, `bench_matrix2.jsonl`) e com o estudo exploratório da dodecatíade (`hermes_dodecatiad_iit3_iit4_exploratory_20261223.md`), e converter as observações em critérios objetivos de viabilidade para o eixo `dodecatiade_IIT`.

## 0. Fontes e hashes

Arquivos lidos diretamente (SHA-256 no momento da leitura):

| Arquivo | SHA-256 |
|---|---|
| `docs/reports_runtime/audits_20261221_22/pyphi_30min_7w_20261223.json` | `3a46f44f3c6179aa18787a317481da51b942f8ff6cf3c6e097295905d5252aad` |
| `docs/reports_runtime/audits_20261221_22/iit_exp_20261223/bench_full.jsonl` | `618a7752aae1670cfeb1850fb9b4ebcf494120d02ca532be29fa22a09454756b` |
| `docs/reports_runtime/audits_20261221_22/iit_exp_20261223/bench_matrix2.jsonl` | `8af92243eba772a2dc12ffda2f287f9466a751f34dfe243bd71b1f193dbbc790` |
| `docs/reports_runtime/audits_20261221_22/hermes_dodecatiad_iit3_iit4_exploratory_20261223.md` | `b4f17b5213e9f46bd4952ca867a53bf05c4b529f58e5bfa031f86927e60b6434` |

Ambiente declarado pelo estudo anterior: PyPhi `2.0.0rc5.dev74+ga01f8e9e` (release dev), máquina com 12 vCPU visíveis e carga externa; os tempos N=10/N=12 não são benchmarks isolados. O harness usado é `docs/reports_runtime/audits_20261221_22/iit_exp_20261223/bench_n.py`: constrói a TPM do anel `self` com `next_i = x_{i-1} XOR x_{i+1} XOR x_i` e ruído de inversão ε=0,1, estado `00…0`, `IIT_4_0_2026`, e chama `pyphi.analyze(..., compute=None)` para CES completo (`compute="full"`) ou `compute="sia"` para SIA. Em timeout, `SIGTERM` grava um `partial` com `elapsed_s` e `peak_rss_mb` do processo pai e encerra com `rc=124`.

Observação de método: RSS no `partial` é `ru_maxrss` do processo pai que recebe o sinal, não o da árvore de workers. Isso importa para interpretar 59,4 MB vs 2389,2 MB (seção 2.5).

## 1. Números exatos observados

### 1.1 `bench_full.jsonl` — CES completo N=10, UPPER_BOUND, orçamento 600 s

Três linhas, todas `rc=124`, `timeout_hit=true`, sem `big_phi`, sem `n_distinctions`, sem `n_relations`:

| tag | workers | wall_s | partial.elapsed_s | partial.peak_rss_mb |
|---|---:|---:|---:|---:|
| `n10_full_w1` | 1 | 600.212315486 | 599.6 | 2389.2 |
| `n10_full_w6` | 6 | 600.024789482 | 599.6 | 60.3 |
| `n10_full_w8` | 8 | 600.069578153 | 599.2 | 59.8 |

Leitura: com 600 s, CES completo N=10 não termina em 1, 6 ou 8 workers. O `peak_rss_mb` é do pai; o caso w1 (2389,2 MB) mostra que o pai pode materializar estruturas grandes, enquanto w6/w8 ficam em ~60 MB no pai. A diferença não prova que a árvore seja pequena; apenas que o medidor é o pai.

### 1.2 `pyphi_30min_7w_20261223.json` — CES completo N=10 e SIA N=12, orçamento 1800 s, 7 workers

O arquivo tem duas entradas:

| tag | n | compute | status | partial.elapsed_s | partial.peak_rss_mb | stderr |
|---|---:|---|---|---:|---:|---|
| `n10_full_w7_1800` | 10 | full | `timeout_1800s` | 1798.8 | 59.4 | (vazio) |
| `n12_sia_w7_1800` | 12 | sia | `timeout_1800s` | 1799.5 | 242.1 | 13 semlocks loky vazados no shutdown |

Então, nesse arquivo, o CES completo N=10 com 7 workers atingiu `timeout_1800s` com `elapsed_s = 1798.8` e `peak_rss_mb = 59.4` (pai). Não há campo `rc` nesse JSON; `rc=124` aparece nas linhas do `bench_full.jsonl` (orçamento 600 s). O N=12/SIA w7 desse mesmo arquivo também estourou o orçamento de 1800 s, com 1799,5 s e 242,1 MB — é uma execução orçamentada, não o job contínuo descrito na seção 3.

**Divergência explícita (necessária).** O par `1800.06 s` e `558,2 MB` informado na solicitação **não aparece** em nenhum dos dois arquivos citados, nem em `/tmp`, nem em `docs/` (busca por `1800.06` e por `558.2` restrita a JSON/JSONL/log/md; o único `558.2` encontrado fora do diretório de auditorias estava em `data/run/kernel-core/multilattice/multi_lattice_history.jsonl`, sem relação com PyPhi). O que os arquivos registram é `1798.8 s / 59,4 MB` (pai, N=10 full w7, 1800 s) e, no orçamento de 600 s, `600.212315486 s / 2389,2 MB` (w1). Possíveis origens não verificadas: (i) `1800.06` como parede incluindo lançamento/telemetria do wrapper, e `558,2 MB` como RSS total da árvore (não do pai); (ii) número de outra execução/aggregador. **Não vou promover esses dois valores a resultados medidos**; se houver telemetria de árvore/wrapper, ela deve ser anexada e o JSON atualizado com o campo correspondente (ex.: `tree_peak_rss_mb`, `wall_incl_launch_s`).

### 1.3 `bench_matrix2.jsonl` — SIA N=10 rápido; N=12 estoura 600 s

Seis linhas. As de N=10 (`compute` implícito SIA, porque não há `compute` e o harness grava `big_phi: null`):

| tag | MIP | workers | wall_s | RSS MB | delta RSS | φ | ii(s) | marg. C/E | tied | partition_score | big_phi |
|---|---|---|---:|---:|---:|---:|---:|---|---|---|---:|---|
| `n10_ub_w1` | UPPER_BOUND | 1 | 0.34 | 60.5 | 13.9 | 0.5913564771744109 | 1.5200309344504992 | 2.75106 / 2.75106 | `partition` | 0.011827129543488218 | null |
| `n10_ub_w6` | UPPER_BOUND | 6 | 0.51 | 60.1 | 13.9 | idem | idem | idem | `partition` | idem | null |
| `n10_ub_w8` | UPPER_BOUND | 8 | 0.41 | 60.4 | 13.9 | idem | idem | idem | `partition` | idem | null |
| `n10_exact_w1` | EXACT | 1 | 0.37 | 60.2 | 13.9 | idem | idem | idem | `partition` | idem | null |

Detalhes: `wall_incl_launch_s` é 0.74 (w1), 1.0 (w6), 0.93 (w8), 0.85 (EXACT w1); `upper_bound_n` é `Infinity` para `big_phi_upper_bound(10,"GENERAL")`, ou seja, o teto geral não é informativo N=10. As linhas N=12 são timeouts:

| tag | n | compute | workers | rc | wall_s | partial.elapsed_s | partial.peak_rss_mb |
|---|---:|---|---:|---:|---:|---:|---:|
| `n12_ub_w1` | 12 | sia | 1 | 124 | 601.373184010 | 599.6 | 6170.6 |
| `n12_ub_w6` | 12 | sia | 6 | 124 | 600.061442199 | 598.7 | 242.6 |

### 1.4 Estudo anterior da dodecatíade (seções 5.2, 5.3, 9.1.1, 9.1.2, 6.4)

- N=10 SIA, UPPER_BOUND: w1 0,354 s (CPU 0,352; RSS 60,1), w6 0,348 s (0,346; 60,3), w8 0,348 s (0,346; 60,8). EXACT: w1 0,379 s (0,377; 60,5), w8 0,343 s (0,341; 60,2). φₛ=0,5913564771744109; ii=1,5200309344504992; margens 2,751060399079259/2,75106039907926; tie `partition`; `partition_score=0,011827129543488218`.
- N=10 CES completo: w1/w6/w8 estouram 600 s no run anterior; w6/w8 estouram 320 s nesta rodada (`rc=124`, sem JSON). O doc registra partial de 2,39 GB (w1) e ~60 MB (w6/w8) de RSS do pai.
- N=12: UPPER_BOUND w8 timeout 590 s; EXACT w8 timeout 320 s; UPPER_BOUND/sym w8 timeout 320 s; w1 timeout 590 s. N=11 fica em 1,16 s; N=13 em 9,08/10,04 s (φₛ=0,431099; ii=1,976040); N=19 falha por limite de repertório (524.288 > 262.144), não por φ=0.
- O doc explicita que N=12 é "não viável no orçamento" e que o penhasco não foi explicado por profile; não atribui causa única.
- Critérios T6/T7 (seção 6.4) já exigem: N=10 w1/6/8 com φₛ idêntico e wall 0,354/0,348/0,348 s; N=12 registrado como timeout/não viável, não como zero.

### 1.5 Âncora empírica de relações (controles completos, substratos de 5 nós)

`docs/reports_runtime/audits_20261221_22/snn_probe_full_controls_20261223.json` (harness `full_controls.py`, estado `(1,0,1,1,0)`, logo N=5) mostra que o número de relações cresce muito mais rápido que o de distinções:

| tag | formalismo | big_phi | n_distinctions | n_relations | sum_phi_relations |
|---|---|---:|---:|---:|---:|
| `zero-control` (DemoSpins baseline) | IIT_4_0_2026 e 2023 | 1.5542172384488706 | 6 | 18 | 0.6865064472308743 |
| `nonzero-control` (DemoSpins habituated) | IIT_4_0_2026 e 2023 | 25.557774413385495 | 13 | 3075 | 24.390705541552144 |
| `zero-control2` (Kilombo conditioned) | IIT_4_0_2026 e 2023 | 64.45164663251421 | 20 | 21480 | 62.29655279822715 |

Dois pontos: (i) 6→18, 13→3075, 20→21480 relações: a relação não é "um par por distinção"; (ii) `big_phi` não é igual a `sum_phi_relations` (25,5578 vs 24,3907; 64,4516 vs 62,2966; 1,5542 vs 0,6865), então não se deve tratar `sum_phi_relations` como Big Φ sem verificar a normalização do formalismo. Esses são N=5; são âncoras de forma, não predição de N=10.

## 2. Por que o CES completo explode em N=10 e o SIA não

### 2.1 O que cada `compute` realmente calcula

- `compute="sia"` (SIA/Φₛ): o `sia()` do PyPhi 2.0 calcula a irreducibilidade do **sistema** — o mecanismo é o sistema inteiro, e a busca é sobre partições/purviews do sistema — mais o requisito de informação intrínseca `ii(s)`. É uma busca de MIP de sistema, não a estrutura completa. No JSON de N=10/SIA, `big_phi`, `n_distinctions` e `n_relations` são `null`: a ausência é intencional, não um valor zero.
- `compute="full"` (CES): `pyphi.analyze(..., compute=None)` exige a estrutura de causa-efeito — distinções (mecanismo + purview), relações entre elas e `big_phi`. É uma composição sobre **todos** os mecanismos e purviews, com agregação de relações, e não uma única busca de MIP de sistema.

Portanto, "SIA em 0,35 s" e "CES em >1800 s" medem coisas diferentes. Compará-los como se o CES fosse "SIA mais um pouco" é o erro de leitura a evitar.

### 2.2 Contagens combinatórias que explodem

Para N nós:

- mecanismos não vazios: `2^N − 1`.
  - N=10: 1023. N=12: 4095.
- pares (mecanismo M, purview P com M ⊆ P): `3^N − 2^N`.
  - N=10: 59049 − 1024 = **58.025**.
  - N=12: 531.441 − 4.096 = **527.345**.
- estados do substrate: `2^N` (N=10: 1024; N=12: 4096).

O SIA de sistema não percorre essas 58.025 pares como se fossem 58.025 MIPs independentes: ele resolve a irreducibilidade do sistema com uma busca de MIP (e o `UPPER_BOUND` usa heurística certificada). O CES full, ao contrário, precisa construir a estrutura: para cada par (M,P) que sobrevive ao critério de distinção, calcula o φ da distinção; depois constrói relações entre distinções e agrega `big_phi`. O número de relações não é limitado por `2^N` nem por `2^N − 1`; nos controles N=5 ele já passa de 21 mil com 20 distinções. A extrapolação para N=10 (1023 mecanismos, até 58.025 pares) coloca a contagem de relações em ordem de milhões a bilhões, dependentes da topologia e do critério de relação — é essa a razão de o orçamento de 1800 s ser insuficiente, e não um detalhe de implementação.

Cuidado: não há, nesta rodada, um contador de `n_distinctions`/`n_relations` para N=10 CES, porque o job não completou. A contagem de 58.025 é a cota de pares (M,P) por fórmula; a contagem real de distinções/relações depende do formalismo e do estado, e só seria conhecida com um job que termine (ou com um contador de progresso inserido antes do timeout).

### 2.3 Por que `UPPER_BOUND` é rápido no SIA (e não prova que CES é rápido)

O docstring de `pyphi/formalism/iit4/_upper_bound_mip.py` (PyPhi 2.0) descreve a rota `UPPER_BOUND`:

- busca de MIP de sistema com grafo de sensibilidade `O(n²)` a partir de tabelas por unidade `O(2^{m_j})`, sem tabelas de corte `2ⁿ`; sementes de cortes de unidade única, varreduras espectrais de Fiedler, componentes por percolação de arestas fracas, todos singletons e starts aleatórios, seguida de descida coordenada gananciosa (flipping, relocação, splits, merges de blocos);
- busca de MIP de mecanismo por programação fractional de Dinkelbach em 2 blocos (exato sobre todas as partições de 2 blocos de origem até 14 unidades) e refinamento ganancioso;
- explicitamente, isso **remove o gargalo exato `O(3ⁿ)` / limite de 20 unidades da DP de SIA exata**.

É por isso que N=10/SIA fecha em 0,34–0,37 s: uma busca heurística certificada sobre o sistema, com poda e sem enumeração exata de todas as partições. Mas isso não reduz a contagem de mecanismos/purviews/relações do CES: `UPPER_BOUND` muda **como** cada MIP é resolvido, não **quantos** MIPs/distinções/relações o CES precisa construir. Além disso, `partition_margin` fica `None` e as famílias de empates são omitidas nessa rota, o que é uma limitação epistemológica (não é exatidão), já registrada no estudo anterior.

### 2.4 Por que o CES continua estourando com 7 workers

Três camadas, em ordem de dominância provável (não fechada por profile):

1. **Custo por par (M,P)**: cada distinção exige avaliação de corte/MIP. Com `UPPER_BOUND`, cada MIP é heurístico, mas há 58.025 pares no pior caso N=10 (e 527.345 em N=12); o custo é soma sobre pares, não uma única otimização.
2. **Construção de relações**: após as distinções, o CES monta relações entre elas e agrega `big_phi`. Os controles N=5 mostram 18/3075/21480 relações para 6/13/20 distinções; a relação é uma fase com cardinalidade própria, muito maior que a de distinções, e cada relação tende a exigir avaliação própria sobre a purview combinada. Isso é uma fase global/estrutural, não um par isolado.
3. **Agregação e memória**: `big_phi`/`sum_phi_relations` exigem materializar/acumular a estrutura; o pai com 1 worker chegou a 2389,2 MB, enquanto o pai com 6/8 ficou em ~60 MB. Isso indica que onde a estrutura é materializada no pai há pressão de memória; com workers, o pai pode agregar de forma diferente, mas a árvore pode consumir mais (o medidor não vê).

Paralelismo: 7 workers em 12 vCPU, com spawn/IPC do loky, dividem a lista de trabalho, mas não eliminam as fases globais (montagem de relações, agregação) nem o custo por par. A evidência é direta: no orçamento de 600 s, w1 600,212 s; w6 600,025 s; w8 600,070 s — todas `timeout`, com wall praticamente idêntico. No orçamento de 1800 s, w7 atinge 1798,8 s e ainda não termina. Se o gargalo fosse um conjunto de pares perfeitamente divisível, seria esperado alguma redução de wall com 6/8 workers; não há. Isso aponta para dominância de fase não divisível ou de custo por par com baixa escala, não para "falta só de CPU".

Também é relevante que o N=12 não é monotônico: N=11 em 1,16 s → N=12 >600 s (todos os workers/modos testados) → N=13 em 9,08/10,04 s. Um gargalo puramente exponencial suave não produz esse pico. A hipótese mais provável no estudo anterior é explosão de empates/partições no caso par simétrico do anel, mas **não foi fechada por profile**; não deve ser afirmada como causa. O mesmo cuidado se aplica a N=10 full: o dado é "não completa no orçamento", não "causa X".

### 2.5 Memória: leitura correta do `peak_rss_mb`

- O `partial` é gravado pelo processo que recebe `SIGTERM` (o pai do harness), usando `resource.getrusage(RUSAGE_SELF).ru_maxrss`. Workers em loky são processos separados e não são somados.
- No orçamento de 600 s, w1 registra 2389,2 MB no pai; w6/w8, 60,3/59,8 MB no pai. No orçamento de 1800 s, w7 registra 59,4 MB no pai. Isso **não** permite afirmar que a execução de 1800 s usou pouca memória total; apenas que o pai ficou nesse patamar. Um medidor de árvore (`ps` em todos os descendentes) é necessário para RSS total. É plausível que o `558,2 MB` da solicitação venha de tal medição de árvore, mas isso não está nos arquivos e não foi verificado.
- O aviso de 13 semlocks loky no shutdown do N=12/SIA é artefato de limpeza de resource_tracker, não resultado nem falha de cálculo. Não deve ser lido como "13 trabalhos perdidos".

### 2.6 O que os números permitem concluir (e o que não permitem)

Permitem concluir:

- CES completo N=10/UPPER_BOUND não completa em 600 s com 1/6/8 workers nem em 1800 s com 7 workers, nesta máquina e nesta configuração (anel `self`, ε=0,1, estado `00…0`, `IIT_4_0_2026`).
- SIA N=10/UPPER_BOUND é estável e rápido (0,34–0,51 s no `bench_matrix2`; 0,354/0,348/0,348 s no estudo anterior), com φ/ii idênticos entre workers e entre UPPER_BOUND/EXACT.
- N=12/SIA/UPPER_BOUND não completa em 600 s (w1 601,373 s; w6 600,061 s) nem em 1800 s (1799,5 s), no orçamento; há um job contínuo sem orçamento em execução (seção 3).
- N=19 não é latência: erro de limite de repertório (524.288 > 262.144).

Não permitem concluir:

- que Big Φ N=10 seja algum valor; não há `big_phi`, `n_distinctions` ou `n_relations` para CES N=10.
- que o CES seja inviável para todo N ou todo substrato; o estudo anterior já cautelava ("não generalizar para todos os N").
- que a causa do N=12 seja empates/partições; é hipótese não perfilada.
- que 1800,06 s/558,2 MB sejam os valores registrados; os arquivos dizem 1798,8 s/59,4 MB (pai).

## 3. N=12 SIA UPPER_BOUND, 7 workers: status PENDENTE / em execução contínua

Há duas coisas distintas e as duas devem ser registradas:

1. **Execução orçamentada de 1800 s (já encerrada por timeout):** `pyphi_30min_7w_20261223.json`, entrada `n12_sia_w7_1800`: `status=timeout_1800s`, `partial.elapsed_s=1799.5`, `partial.peak_rss_mb=242.1`, com aviso de 13 semlocks loky. Não há φ, `big_phi` ou contagem. Isso é timeout, não φ=0.
2. **Execução contínua sem timeout de encerramento (em andamento):** iniciada em `2026-12-23T18:13:43Z`, via `/tmp/run_pyphi_n12_continuous.py`, comando:

```
COMPUTE=sia PYPHI_WELCOME_OFF=1 /content/venvs/pyphi/bin/python bench_n.py 12 UPPER_BOUND 7 self
```

com `cwd` em `docs/reports_runtime/audits_20261221_22/iit_exp_20261223`. Saídas previstas:

- `docs/reports_runtime/audits_20261221_22/pyphi_n12_continuous_7w_20261223.jsonl` — evento `started` (pid 283998, n=12, UPPER_BOUND, 7 workers, compute=sia) e, a cada marco, `milestone` com `elapsed_s`, `ts_utc`, `loadavg`, `tree` (`n_procs`, `total_rss_mb`, `total_pcpu`) e `cpu_worker_hours_est`.
- `docs/reports_runtime/audits_20261221_22/pyphi_n12_continuous_7w_20261223.json` — resumo final (só ao término; não existia na leitura).

Marcos programados: **30 min (1800 s), 60 min (3600 s), 120 min (7200 s), 180 min (10800 s), 240 min (14400 s), 300 min (18000 s), 360 min (21600 s)**. O script amostra a cada 15 s e escreve o marco quando `elapsed >= marco`; o processo filho não é envolvido por `timeout`, então ele roda até sair ou ser morto externamente. Nada nesse job autoriza dizer "N=12 completou" ou "N=12 φ=0".

Status verificado na leitura: PID 283998 (`bench_n.py 12 UPPER_BOUND 7 self`) em execução, ~4 min 14 s de elapsed, 83 MB RSS no pai, 7 workers loky em uso; o JSONL ainda só tinha o evento `started` (o primeiro marco é 30 min). Portanto: **PENDENTE DE EXECUCAO / EM EXECUCAO CONTINUA EM BACKGROUND**, sem resultado. Se o job for interrompido, o registro deve ser `killed/timeout`, com o marco mais recente, e não φ=0.

Critério de encerramento para esse job: (a) completar e emitir φ/ii/margins/tied/`big_phi=null` (SIA não preenche contagem de relações); (b) ser morto/exceder um limite operacional e registrar `killed` com elapsed/RSS/marcos; ou (c) permanecer em execução e ser reportado como "em andamento" em cada atualização. Não usar timeout implícito do harness como se fosse resultado.

## 4. Critérios objetivos de viabilidade para `dodecatiade_IIT`

Proposição: `dodecatiade_IIT` é um eixo de medição (contrato por escala/formalismo/regime/estado/config), não um calculador único. Os critérios abaixo complementam o gate de admissibilidade e os testes T1–T8 do estudo anterior e devem ser aplicados a todo registro novo.

### 4.1 Gates objetivos

- **G1 — Contrato e ausência de zero enganoso.** `status` em `{ok, timeout, error, null_sia}`; `timeout`/`error`/`null_sia` nunca podem ser lidos como φ=0. `big_phi` só com `big_phi` non-null se o CES completou; em SIA/partial, `big_phi: null` e `n_distinctions`/`n_relations` podem ser `null` com razão explícita. Toda linha com φ=0 precisa de categoria diagnóstica (`signed_phi < 0`, `ii == 0`, `null_sia`+`reasons`, ou `coverage/degenerate`).
- **G2 — Orçamento declarado e veredito de viabilidade.** Cada execução carrega `budget_s`, `timeout_hit`, `elapsed_s`, `peak_rss_mb` (pai) e, quando disponível, `tree_peak_rss_mb`. Viabilidade de CES exige **medição**, não extrapolação: mediana de réplicas (mínimo 3) com wall ≤ 0,5 × budget e RSS de árvore ≤ 0,5 × RAM; caso contrário, o veredito é "não viável neste orçamento", com o partial contando distinções/relações se o harness os expuser.
- **G3 — SLO de SIA.** Interativo: N≤10 com wall < 1 s (medição: 0,34–0,37 s no `bench_matrix2`; 0,354 s no estudo anterior). Offline: N≤13 com wall ≤ 10 s (medição: 1,16 s em N=11; 9,08/10,04 s em N=13). N=12 fica **fora do SLO até ser perfilado**; N=19 é erro hard de repertório, não resultado. Se `UPPER_BOUND` e `EXACT` divergirem em φ ou se `partition_margin` for `None` sem declarar, o registro não pode ser usado como exato.
- **G4 — CES só com recorte explícito.** CES completo N=10 não é operação padrão em 600 s nem 1800 s com 7 workers. Se Big Φ for obrigatório, o recorte deve ser explícito (subconjunto de mecanismos/purviews, N efetivo menor, ou coarse-graining pré-registrado), com `n_eff`, hash da TPM, formalismo, estado e unidades declarados; e o registro deve dizer se é CES completo do recorte ou limite. Não usar "N=10" genérico como CES padrão.
- **G5 — Coarse-graining como triagem, não como substituto.** Operador de coarse-graining deve ser pré-registrado (ex.: fusão de nós com colunas de TPM idênticas/equivalência funcional, ou agrupamento por classe funcional), com regra determinística, `n_eff`, hash da TPM e o mapeamento original→quociente. Medir **grão fino e grão grosso** no mesmo registro; usar o grosso só para triagem/orçamento e nunca apresentar φ do quociente como φ do sistema original. Exigir mesma unidade (ibits), mesmo formalismo e mesmo estado; se a invariância não for teoricamente garantida, declarar que a comparação é descritiva.
- **G6 — Poda de distinções com trilha de auditoria.** Poda só com regra pré-registrada (ex.: φ de distinção < ε, cap de tamanho de mecanismo, cap de purview, ou critério de irrelevância causal) e com contagem descartada, soma de φ descartada e efeito em `big_phi`/φₛ. Exigir reprodutibilidade a partir de `tpm_sha256 + regra + limiar`; validar numa amostra aleatória que as distinções descartadas não alteram a agregação além do declarado. Poda silenciosa para caber no orçamento é proibida em registro de resultado.
- **G7 — Modelo de custo com medição.** Medir throughput por par (M,P) e por relação em N pequeno (5 e 10, quando o CES completar) e usar isso para prever N=12/13; qualquer previsão deve ser rotulada como `forecast` com método e incerteza, não como medição. Gate de viabilidade: `forecast_measured_throughput` dentro do orçamento com margem de 2×, senão rebaixar para SIA + limite/upper bound e registrar o recorte.
- **G8 — Aceitação do eixo (definition of done adicionada).** Além de T1–T8: T9 — CES N=10 em 1800 s/7 workers deve produzir ou `timeout` com partials e sem `big_phi` (o observado é timeout/1798,8 s/59,4 MB no pai); T10 — N=12/SIA/UPPER_BOUND/7 workers deve produzir resultado ou registro explícito de `killed/timeout`, nunca φ=0 nem ausência de registro; T11 — todo registro deve ter `layer` (features|nós), `n_nodes`/`n_features`, `formalism_version`, `mip_search`, `workers`, `budget_s`, `seconds`, `peak_rss_mb` e `tpm_sha256`; T12 — a mesma configuração deve ser reproduzível (ou divergência explicada por versão/carga/estado).

### 4.2 Tabela-resumo de medições para os gates

| Caso | compute/MIP | workers | resultado | wall (s) | RSS pai (MB) | status |
|---|---|---|---|---:|---:|---|
| N=10 anel self ε=0,1 state 00…0 | SIA/UPPER_BOUND | 1/6/8 | φ=0,5913564771744109; ii=1,5200309344504992 | 0,34/0,51/0,41 (`bench_matrix2`); 0,354/0,348/0,348 (estudo) | 60,5/60,1/60,4; 60,1/60,3/60,8 | ok |
| N=10 idem | SIA/EXACT | 1 | idem | 0,37 (`bench_matrix2`); 0,379 (estudo) | 60,2; 60,5 | ok |
| N=10 anel self ε=0,1 | CES/UPPER_BOUND | 1/6/8 | sem resultado | 600,212/600,025/600,070 | 2389,2/60,3/59,8 | timeout 600 s |
| N=10 idem | CES/UPPER_BOUND | 7 | sem resultado | 1798,8 | 59,4 (pai) | timeout 1800 s |
| N=12 anel self ε=0,1 | SIA/UPPER_BOUND | 1/6 | sem resultado | 601,373/600,061 | 6170,6/242,6 | timeout 600 s |
| N=12 idem | SIA/UPPER_BOUND | 7 (orçamento) | sem resultado | 1799,5 | 242,1 | timeout 1800 s |
| N=12 idem | SIA/UPPER_BOUND | 7 (contínuo) | em execução | — | — | pending |
| N=11 anel self ε=0,1 | SIA/UPPER_BOUND | 1 | φₛ=0,532221; ii=1,672034 | 1,16 | 97,0 | ok |
| N=13 anel self ε=0,1 | SIA/UPPER_BOUND | 1/6 | φₛ=0,431099; ii=1,976040 | 9,08/10,04 | 108,0/106,5 | ok |
| N=19 | SIA/UPPER_BOUND | 1/6 | erro hard (repertório) | — | — | error (524.288 > 262.144) |

## 5. Amarração com o estudo anterior da dodecatíade

- **Consistência:** o estudo anterior já concluiu que o CES completo N=10 não é operação padronizada em 600 s com 1/6/8 workers e que o SIA é a operação de triagem; esta rodada estende a observação para 1800 s/7 workers e o resultado é o mesmo veredito (timeout, sem φ). Não há contradição; há maior dureza do limite de orçamento.
- **Correção de escopo:** os 0,35 s de N=10 são SIA, não CES. O JSON de SIA tem `big_phi: null`, `n_distinctions: null`, `n_relations: null`. Citar "N=10 em 0,35 s" como se fosse Big Φ seria uma mistura de camadas, exatamente o tipo de erro que o estudo anterior proíbe (seção 6.5).
- **Empates/capa:** o resultado N=10/SIA tem `tied=["partition"]`, `partition_margin=0.0` e `partition_score=0,011827129543488218`. Isso é diagnosticamente relevante: o φₛ é do MIP selecionado; o estudo anterior mostrou casos com runner-up positivo e φₛ=0 por cap/empate. O registro deve separar φₛ do MIP de φₛ máximo no conjunto de empates, conforme 6.1/6.2.
- **N=12:** o estudo anterior registra timeout em 1/6/8 workers e EXACT/sym em 320–590 s e trata como não viável no orçamento, sem profile. Esta rodada mantém esse status e adiciona a execução contínua sem orçamento (seção 3). A não monotonia N=11 → N=12 → N=13 permanece um achado aperfeiçoável, não um resultado causal.
- **Limitações herdadas:** N=12 sem profile; CES N=10/12 sem resultado; versão dev PyPhi e carga externa; "42 features" não são 42 nós; nenhum TPM "da Dodecatíade" instanciado no PyPhi. Nenhum desses pontos é resolvido por este relatório; ele apenas reforça a necessidade de gates G1–G8 e testes T9–T12.

## 6. O que não está estabelecido / próximos passos

1. **Big Φ N=10:** não medido. Próximo passo útil é um CES com orçamento maior **ou** recorte explícito, com contador de distinções/relações e progresso, para saber onde o tempo é gasto (pares vs relações vs agregação). Sem isso, qualquer estimativa de Big Φ é extrapolação.
2. **Profile do N=12:** medir contagem de pares/disticoes/relações e RSS de árvore em N=11/12/13 com timeouts curtos, para testar a hipótese de empates/partições. O job contínuo N=12/SIA não perfilia CES; ele mede SIA.
3. **Medição de árvore:** adicionar `tree_peak_rss_mb` e `wall_incl_launch_s` ao harness, para resolver a divergência 1798,8/59,4 vs 1800,06/558,2.
4. **Reprodutibilidade:** pinar PyPhi (commit), isolar carga, registrar hash da TPM e reexecutar N=10/SIA e N=12/SIA com 1/6/7/8 workers; comparar φ/ii/margins/tied.
5. **Critérios G1–G8 e T9–T12:** implementar como validação de schema/CI (rejeitar timeout como φ=0; rejeitar `big_phi` em SIA; exigir contagem quando CES completo; exigir trilha de coarse-graining/poda).

## 7. Reprodutibilidade

Comandos principais (do harness e do estudo):

```
# SIA N=10, UPPER_BOUND, 7 workers (referência rápida)
COMPUTE=sia PYPHI_WELCOME_OFF=1 /content/venvs/pyphi/bin/python bench_n.py 10 UPPER_BOUND 7 self

# CES N=10, UPPER_BOUND, orçamento 1800 s, 7 workers (o que estourou)
COMPUTE=full PARTIAL_OUT=/tmp/part_n10_full_w7_1800.json timeout 1800 \
  /content/venvs/pyphi/bin/python bench_n.py 10 UPPER_BOUND 7 self

# N=12 SIA contínuo, sem timeout de encerramento
COMPUTE=sia PYPHI_WELCOME_OFF=1 /content/venvs/pyphi/bin/python bench_n.py 12 UPPER_BOUND 7 self
```

Artefatos: `pyphi_30min_7w_20261223.json`, `iit_exp_20261223/bench_full.jsonl`, `iit_exp_20261223/bench_matrix2.jsonl`, `iit_exp_20261223/bench_n.py`, `iit_exp_20261223/full_controls.py`, `snn_probe_full_controls_20261223.json`, `pyphi_n12_continuous_7w_20261223.jsonl`, e este relatório.