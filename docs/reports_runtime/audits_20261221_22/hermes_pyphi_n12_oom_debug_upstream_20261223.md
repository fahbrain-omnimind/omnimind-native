# Auditoria de OOM — PyPhi 2.0, N=12 SIA UPPER_BOUND, 7 workers (2026-12-23)

**Doc:** `hermes_pyphi_n12_oom_debug_upstream_20261223`
**Data:** 2026-12-23 (UTC)
**Autor:** Hermes Agent (runtime autônomo)
**Alvo:** `/content/venvs/pyphi` — PyPhi `2.0.0rc5.dev74+ga01f8e9e` (release dev), Python 3.13
**Reprodução:** `bench_n.py 12 UPPER_BOUND 7 self` com `COMPUTE=sia`
**Status:** auditoria de causa + rascunho de issue upstream. Nenhum φ de N=12 foi produzido: o job terminou com `rc=1` e `TerminatedWorkerError`/SIGKILL(-9). Timeout/OOM **não** é φ=0.

---

## 0. Sumário executivo

1. O registro contínuo (`pyphi_n12_continuous_7w_20261223.jsonl`/`.json`) mostra 4 marcos, não uma curva contínua:
   **25,3 GB (30 m) → 21,5 GB (60 m) → 27,1 GB (120 m) → 40,3 GB (180 m)**, e morte por SIGKILL(-9) em **200,58 m** sem RSS amostrado nesse instante.
   A série **não é monotônica**: há uma queda de 3,8 GB entre 30 m e 60 m. O crescimento acumulado do marco 30 m ao 180 m é +15,0 GB, mas com um vale no meio. A curva real entre marcos não está registrada (o monitor amostrava a cada 15 s e gravava só nos marcos).
2. **Medição nova nesta auditoria (210 s, N=12, UPPER_BOUND, 7 workers):** o pai fica em **81,5 MB RSS** (15 threads), enquanto os **7 workers ficam em 1,09–1,63 GB cada**; a soma da árvore é **8,38 GB** e estabiliza após ~3 min. Ou seja, nos primeiros ~3,5 min o consumo é **local aos workers**, não acumulação no pai. Isso descarta, para a fase inicial, a hipótese de que o pai segure a lista de resultados de todas as partições.
3. **Código:** não existe limite global de RAM, não existe reciclagem de workers loky (`max_tasks_per_child` não é passado), não existe redução streaming (o pai acumula os resultados de todos os chunks antes do `reduce`), e `memory_ceiling_percentage/bytes` restringe **somente caches em memória**, por processo — não o RSS do processo, não a soma dos workers. Com cgroup `memory.max=max`, o teto por processo é 50% de 52 GB = **26 GB por processo**, aplicado independentemente a cada um dos 7 workers.
4. **Mecanismo provável (parcialmente confirmado):** o A/B mostra que os **caches de repertório** são ~12× do pico de RSS na mesma carga (688,5 MB sem cache vs 8382,8 MB com cache, 7 workers, ~230 s). Restam não isolados a contribuição do alocador/fragmentação e, em fases posteriores, uma possível queda para o varredura exaustiva de partições em algum par (527.345 partições; pai acumulando resultados). O registro original de 200 min não permite separar essas fases.
5. **"Por que só 7 workers":** as outras combinações (EXACT, `sym`, 1/6 workers) foram mortas por **orçamento de 320–600 s**, antes de entrarem no regime de memória observado aqui. Não há evidência de que EXACT/`sym` usem menos memória por unidade de tempo; a diferença é **duração/orçamento**, não modo. N=11 fecha em 1,16 s e N=13 em 9,08/10,04 s; N=12 é um penhasco não monotônico.
6. **Upstream:** a busca por issues do GitHub (`wmayner/pyphi`) para OOM/loky/UPPER_BOUND retornou **0** resultados; "memory" retornou 3, nenhuma relacionada a OOM/loky. Não existe issue aberto sobre este caso; o rascunho na seção 9 é novo. Não foram inventados números de issue.

---

## 1. Fontes, hashes e ambiente

| Arquivo | SHA-256 (leitura 2026-12-23) |
|---|---|
| `.../audits_20261221_22/pyphi_n12_continuous_7w_20261223.jsonl` | `cb8eb32ba367680eb2e046eb76bb0af7ada259cc82c859dd7a3d6d3acc3b3cfb` |
| `.../audits_20261221_22/pyphi_n12_continuous_7w_20261223.json` | `d1f9c74b273589ee951edf80cb2bebc4e5c7e9b4922c45113d963bdbc3a342d2` |
| `.../audits_20261221_22/hermes_dodecatiad_iit3_iit4_exploratory_20261223.md` | `b4f17b5213e9f46bd4952ca867a53bf05c4b529f58e5bfa031f86927e60b6434` |
| `.../audits_20261221_22/hermes_ces_n10_amarracao_dodecatiade_20261223.md` | `98bd2d7f33e22b8ca8cdfb26d6c0f078d1f3d07c63028a8c8761109660da5e7a` |

Ambiente: Linux 6.6.159+, 12 vCPU, 52 GB de RAM, sem swap. `/sys/fs/cgroup/memory.max` = `max` (sem limite de cgroup); `memory.peak` = 55.296 GB. A máquina tinha carga externa (loadavg 10–15 durante o job).

> Observação de caminho: `iit_exp_20261223/` **não** existe na raiz do repo; existe em
> `docs/reports_runtime/audits_20261221_22/iit_exp_20261223/` (`bench_n.py`, `bench_full.jsonl`,
> `bench_matrix2.jsonl`, `diag_sia.py`, `full_controls.py`, runners/logs). O relatório
> `hermes_ces_n10...` usa esse caminho completo. O histórico do N=12 EXACT/sym (~320–590 s)
> está no estudo dodecatíade (seções 5.2 e 9.1.2) e em `bench_matrix2.jsonl`.

---

## 2. O registro do job contínuo (fato direto)

Comando: `COMPUTE=sia PYPHI_WELCOME_OFF=1 /content/venvs/pyphi/bin/python bench_n.py 12 UPPER_BOUND 7 self`,
cwd `.../audits_20261221_22/iit_exp_20261223`, PID 283998, início `2026-12-23T18:13:43Z`.

| Marco | elapsed_s | ts_utc | loadavg (1/5/15) | n_procs | total_rss_mb | total_pcpu | cpu_worker_hours_est |
|---|---:|---|---|---:|---:|---:|---:|
| 30 min | 1800.06 | 18:43:44Z | 11.93 / 15.40 / 15.60 | 10 | 25341.2 | 643.1 | 3.5001 |
| 60 min | 3600.18 | 19:13:44Z | 15.69 / 14.30 / 13.76 | 10 | 21547.0 | 659.2 | 7.0004 |
| 120 min | 7200.29 | 20:13:44Z | 10.50 / 11.42 / 11.43 | 10 | 27086.1 | 672.7 | 14.0006 |
| 180 min | 10800.46 | 21:13:44Z | 11.41 / 11.34 / 11.88 | 10 | 40256.9 | 677.4 | 21.0009 |
| fim | 12035.0 | 21:34:18Z | — | — | — | — | 23.4014 |

Leitura exata:

- 40256,9 MB = **40,26 GB** (decimal) no marco de 180 min; `rc=1`, `TerminatedWorkerError`, exit codes `{SIGKILL(-9)}`.
- `n_procs=10` com 7 workers: 1 pai + 7 workers + 2 auxiliares loky (resource tracker/reaper) — compatível, mas **não foi fotografado com `ps`**; é inferência pela contagem.
- `cpu_worker_hours_est = wall×7/3600`: é um **teto assumindo 7 workers ocupados o tempo todo**, não CPU medida. `total_pcpu` (~643–677%) sugere ~6,4–6,8 núcleos médios, então o estimador é plausível, mas não é medição de CPU.
- **Não existe marco de 240 min e não existe RSS em 200,58 min**: o processo foi morto antes do próximo marco. A curva termina em 40,3 GB/180 min; o valor em 200,58 min é desconhecido.
- O monitor amostava a cada 15 s (`run_pyphi_n12_continuous.py`, `sample_tree_stats`) mas **só escrevia nos marcos**; portanto os intervalos 30–60, 60–120 e 120–180 min são cegos. A "curva" de 4 pontos não revela monotonicidade, degraus ou restarts.
- A soma de RSS por processo **duplica páginas compartilhadas** (libs, memória compartilhada): é um teto superior, não memória única. O OOM ocorreu mesmo assim, mas o valor "40,26 GB" não deve ser lido como memória exclusiva do job.

---

## 3. Cruzamento com relatórios anteriores e com o histórico

### 3.1 `hermes_dodecatiad_iit3_iit4_exploratory_20261223.md`

- N=12/SIA/UPPER_BOUND: w8 timeout 590 s; EXACT w8 320 s; UPPER_BOUND/`sym` w8 320 s; w1 590 s (rodada anterior 600 s com 1 e 6 workers).
- N=11: 1,16 s (φₛ 0,532221; ii 1,672034). N=13: 9,08 s (w1) / 10,04 s (w6), φₛ 0,431099, ii 1,976040. N=19: erro hard de repertório (524.288 > 262.144).
- O doc trata N=12 como **"não viável no orçamento"** e **não** atribui causa única; diz explicitamente que o penhasco não foi perfilado e que a hipótese de explosão de ties/partições não foi fechada.
- Consequência para esta auditoria: o doc **não** registra nenhum RSS de árvore nem duração >600 s para N=12. O job de 200 min é uma execução nova, sem orçamento, e o primeiro registro a atravessar a faixa de 60–180 min.

### 3.2 `hermes_ces_n10_amarracao_dodecatiade_20261223.md`

- Registra `1800,06 s / 558,2 MB` como "informado na solicitação" e **explicitamente não encontra** esses valores nos arquivos; os valores reais são `1798,8 s / 59,4 MB` (pai, N=10 full w7, orçamento 1800 s) e `600,212 s / 2389,2 MB` (w1, 600 s). Este audit segue essa regra: **não promove 1800,06/558,2 a medição**.
- Esclarece que o `partial.peak_rss_mb` é `ru_maxrss` do **processo pai** (que recebe SIGTERM), não a soma dos workers; e que o aviso de "13 semlocks loky no shutdown" é artefato de limpeza do resource_tracker, não resultado.
- Tabela de referência: N=10 full w1/w6/w8 = 600,212/600,025/600,070 s com partial RSS do pai 2389,2/60,3/59,8 MB; N=12 SIA w1/w6 = 601,373/600,061 s com 6170,6/242,6 MB no pai; N=12 w7 orçado 1800 s = 1799,5 s / 242,1 MB no pai.

### 3.3 `iit_exp_20261223/bench_full.jsonl` e `pyphi_30min_7w_20261223.json`

- N=10 CES/UPPER_BOUND: três linhas `rc=124`, 600,0–600,2 s, sem `big_phi`; partial do pai 2389,2 MB (w1), 60,3 (w6), 59,8 (w8).
- N=12/SIA/w7 orçado 1800 s: `timeout_1800s`, 1799,5 s, 242,1 MB no pai, 13 semlocks loky. Não há φ.
- `bench_matrix2.jsonl`: N=12 w1 601,373 s/6170,6 MB e w6 600,061 s/242,6 MB no pai (timeouts de 600 s).

### 3.4 Divergências e lacunas registradas

- `1800,06 s / 558,2 MB` não existe em nenhum arquivo consultado (o próprio relatório anterior já registra isso). **Não é medição.**
- O valor de RSS em 200,58 min não existe: o job foi morto antes do marco de 240 min.
- A série de 4 marcos tem só 4 amostras em 200 min; qualquer afirmação sobre "curva" entre marcos é inferência.
- O relatório dodecatíade afirma que N=12 não foi perfilado; esta auditoria adiciona um perfil de 210 s (seção 6), não um perfil de 200 min.

---

## 4. O que o PyPhi instalado oferece hoje (inspeção do código)

### 4.1 Configuração (`conf/infrastructure.py`, `conf/formalism.py`)

| Chave | Default | Efeito |
|---|---|---|
| `infrastructure.parallel` | `False` | master switch; `bench_n.py` força `True` quando workers>1 |
| `infrastructure.parallel_workers` | `-1` | −1 = todos os cores (`cpu_budget`, 12 aqui); `-2` = todos menos um; não pode ser 0 |
| `infrastructure.parallel_backend` | `"local"` | `local` (loky/processos), `thread`, `auto` (processos se GIL ligado) |
| `infrastructure.parallel_partition_evaluation` | `{parallel: True, sequential_threshold: 64, chunksize: 4096, progress: False}` | partições do sistema na SIA: **chunksize 2^12**, gate 2^6 |
| `infrastructure.parallel_distinction_evaluation` | threshold 2^8, chunksize 2^6 | mecanismos/purviews do CES |
| `infrastructure.parallel_mechanism_partition_evaluation` | `parallel: False`, chunksize 2^13 | partições de mecanismo: serial por padrão |
| `infrastructure.parallel_relation_evaluation` | `parallel: False`, chunksize 2^13 | relações: serial por padrão |
| `infrastructure.memory_ceiling_percentage` | `50` | teto dos **caches em memória**, em % da memória do processo (cgroup ou física) |
| `infrastructure.memory_ceiling_bytes` | `None` | teto absoluto dos caches, por processo; substitui o percentual |
| `infrastructure.cache_repertoires` | `True` | cache de repertórios dentro do sistema |
| `infrastructure.cache_potential_purviews` | `True` | cache de purviews candidatas por mecanismo |
| `infrastructure.clear_system_caches_after_computing_sia` | `False` | limpar caches do sistema ao fim do SIA (só no pai) |
| `formalism.iit.shortcircuit_sia` | `True` | para no primeiro SIA falsy (`is_falsy`), se ocorrer |
| `formalism.iit.mip_search` | `EXACT` | `UPPER_BOUND` usa o finder rápido/upper-bound |
| `formalism.iit.system_partition_scheme` | `DIRECTED_SET_PARTITION` | esquema de partições do sistema |

`PYPHI_PARALLEL_WORKERS` (env) adicionalmente limita `get_num_processes()` (`parallel/__init__.py:49-79`); `cpu_budget` respeita affinity/cgroup/SLURM.

### 4.2 Paralelo e chunking (`parallel/`)

- `LocalMapReduce` usa **`get_reusable_executor(max_workers=num_workers, env=BLAS_ENV)`** (`local_process.py:251`): executor **reutilizável**; o código não passa `max_tasks_per_child`, então os workers vivem tanto quanto o processo pai. Não há limite de memória por worker nem reciclagem.
- `iter_chunks` (`chunking.py:55-95`) monta `k = max(ceil(n/chunksize), num_workers)` fatias; com chunksize 4096 e 7 workers, N=12 (527.345 partições direcionadas) daria ~128 chunks, não 7.
- `_run_parallel` **submete todos os chunks de uma vez** e `collect_chunk_futures` faz `results.extend(chunk_results)` em lista única no pai (`local_process.py:254-298`, `_common.py:88-125`). O `reduce` roda só no fim. Não há streaming nem descarte antes do redutor.
- Workers rodam com snapshot de config e **paralelismo aninhado desligado**; `BLAS_ENV` força 1 thread por libBLAS (`parallel/_resources.py`).
- `collect_chunk_futures` cancela os futuros pendentes em erro/short-circuit, mas não libera memória alocada nos workers nem força reciclagem.

### 4.3 SIA em IIT 4.0 (`formalism/iit4/__init__.py`, `formalism.py`)

- `sia()` materializa o gerador de partições do sistema (`:1491-1496`), tenta o **finder rápido** (`_make_fast_mip_finder`, `_upper_bound_mip.system_applicable` + `find_system_mip`) e só então cai para `_find_mip_for_fixed_state` com `partitions=list(remaining)` (`:1524-1549`).
- Se há mais de um especificado-state de causa/efeito, o código faz o **produto cartesiano** e chama `find_mip` para **cada par** (`:1573-1586`). Medição nesta auditoria para N=12 (anel `self`, estado 0…0): **4 cause_specs × 1 effect_spec = 4 pares**. Portanto até 4 varreduras completas de partições podem ocorrer em um SIA.
- `_find_mip_for_fixed_state` (`:2049-2125`) faz `map_reduce(evaluate_partition, partitions)` com `shortcircuit_func=is_falsy` quando `shortcircuit_sia=True`, reduz com `resolve_ties.sias` e calcula runner-up/margem só se o varredor for completo (`len(candidates) == len(partitions)`).
- O finder rápido depende de `_kernels.enabled()`/`_kernels.supports(system)`; verificado **True** para N=10–13 nesta máquina, com `DIRECTED_SET_PARTITION` e GID. Ainda assim, o fallback existe e é caro.
- `formalism.py:443-458`: o MIP de **mecanismo** paraleliza sobre os specified-states (`ordered=True`), não sobre partições.

### 4.4 Cache, GC e limites (`cache/`, `cache_utils.py`)

- Caches em memória são `ByteBoundedStore` com LRU por **bytes** (`cache/__init__.py:65+`, `cache/cache_utils.py:158+`). O teto é `memory_ceiling_bytes` ou `memory_limit_bytes × memory_ceiling_percentage/100` (`:124-139`).
- `memory_limit_bytes()` usa o limite de cgroup (menor ancestral) ou, na ausência, a memória física total (`:39-121`). Aqui cgroup = `max` → 52 GB → **26 GB por processo**.
- O docstring/`memory_full()` deixa claro que o teto é sobre **caches**, e `memory_ceiling_bytes` é comparado ao RSS do processo, mas os caches são "uma pequena parte" do RSS (`conf/infrastructure.py:198-215`). **Não há limitador de RSS do processo nem soma entre processos.**
- Eviction de LRU não devolve memória ao SO: o CHANGELOG upstream (main, seção de caches) diz explicitamente: *"Eviction does not lower resident memory — freeing Python objects returns their memory to the process allocator, rarely to the operating system."* Ou seja, mesmo com teto de caches, o RSS pode ficar no patamar atingido.
- `joblib.Memory` (`cache/__init__.py:34-62`) é cache **em disco** (`constants.DISK_CACHE_LOCATION`); arrays vindos do cache de disco podem ser mapeados/travesados e contribuir para RSS, mas é um vetor separado.
- Não há GC explícito, `gc.freeze()`, `malloc_trim` ou chamada de `gc.collect()` no caminho de paralelo. O Python pode manter arenas obsoletas.

### 4.5 O que **não** existe (gap)

- Sem orçamento global de RAM / sem `memory_budget` que some pai+workers.
- Sem `max_tasks_per_child`/reciclagem de workers loky.
- Sem redução streaming (o pai segura todos os resultados até o `reduce`).
- Sem limite por worker nem detecção de proximidade de OOM (`OOM`/`memory.max` não é consultado pelo PyPhi).
- Sem telemetria interna de RSS por worker; `pyphi.cache.info()` expõe caches, não RSS.

---

## 5. Diagnóstico: por que cresceu e por que 7 workers

### 5.1 Medição nova (210 s)

Comando: `bench_n.py 12 UPPER_BOUND 7 self` (idêntico ao job original), monitorando `/proc/<pid>/status` a cada 5 s na árvore de processos.

| t_s | n_procs | tree_rss_mb | pai RSS | workers RSS (MB) |
|---:|---:|---:|---:|---|
| 40.2 | 11 | 1102,3 | 81,5 | 121–175 (7 workers) + helpers |
| 45.2 | 11 | 1264,0 | 81,5 | ~144–203 |
| 50.2 | 11 | 1413,3 | 81,5 | ~160–222 |
| 55.2 | 11 | 1584,0 | 81,5 | ~184–251 |
| 70.3 | 11 | 2199,5 | 81,5 | ~259–360 |
| 195.5 | 11 | 8310,1 | 81,5 | ~1083–1633 |
| 210.6 | 11 | 8382,8 | 81,5 | ~1090–1628 |

- O **pai fica em 81,5 MB** durante todo o intervalo (15 threads, provavelmente BLAS/OpenMP); os workers sobem de ~130 MB para ~1,1 GB cada em ~3 min e depois **estabilizam** em ~8,3–8,4 GB totais.
- `n_procs=11` aqui inclui o wrapper `timeout`, o pai, 7 workers e 2 auxiliares loky (diferente dos 10 do registro original, que não incluía o wrapper).
- Interpretação: nos primeiros ~3,5 min, o crescimento é **por worker**, e a soma é dominada pelos 7 workers. Isso **não** explica sozinho os 40,3 GB de 180 min, mas mostra que o pai não é o acumulador nessa fase.
- **A/B de cache (mesma carga, 7 workers, ~230 s):** com `cache_repertoires=True` o pico foi **8382,8 MB** (210,6 s); com `cache_repertoires=False` o pico foi **688,5 MB** (150,7 s, 11 procs). Redução de ~12× no patamar, sem φ em nenhum dos dois (ambos encerrados por `timeout`, rc=124). Isso aponta fortemente para os **caches de repertório** como dominante do consumo por worker na fase observada.
- Limitações: soma de RSS duplica páginas compartilhadas (teto superior); é uma fatia de 210 s, não 200 min; a corrida foi encerrada por mim (não por OOM); não há tempo de CPU por worker nem `pyphi.cache.info()` por worker.

### 5.2 Hipóteses, com o que sustenta cada uma

- **H1 — Caches por worker + retenção de alocador (principal, com evidência A/B).**
  `cache_repertoires`/`cache_potential_purviews` são por processo; cada worker acumula entradas (repertórios sobre 2^12 estados são grandes) e o LRU só estabiliza o conteúdo, não o RSS (CHANGELOG upstream). 7 workers com tetos independentes de 26 GB podem somar várias dezenas de GB. **A/B:** `cache_repertoires=False` reduziu o pico de 8382,8 MB para 688,5 MB (~12×) na mesma carga/7 workers.
- **H2 — Queda para o varredura exaustiva em algum par (especificado-state).**
  N=12 tem 4 pares; se um par não for atendido pelo finder rápido, `_find_mip_for_fixed_state` materializa 527.345 partições e o pai acumula todas as avaliações antes do `reduce`. Isso explicaria picos no pai e degraus, mas **não foi observado nos primeiros 210 s** (pai 81 MB). Sustentação: código (`:1524-1549`, `:2084-2104`) e o tamanho do espaço (527.345).
- **H3 — Fragmentação/Aliquotação em longa duração.**
  Workers longe vivos + alocações grandes/variáveis → arenas obsoletas; RSS sobe devagar e não volta. Sustentação: CHANGELOG upstream (eviction não devolve RSS) e a forma não monotônica do registro original (queda de 3,8 GB sugere restart/remoção de processo, não liberação de objeto).
- **H4 — Acúmulo ao longo das 4 varreduras.**
  Cada par pode popular caches distintos; o registro original tem 4 marcos e possivelmente 4 fases. Sustentação: 4 pares medidos; mas sem log por par, é hipótese.
- **Descartado para a fase inicial:** acúmulo da lista de resultados no pai (pai 81 MB).

### 5.3 Por que 7 workers e por que não as outras combinações

- 7 workers = 7 cópias independentes do teto de caches (26 GB cada no papel) e 7 sets de alocador; o ganho de wall para N≤13 é nulo/negativo nos dados anteriores (N=10 w1 0,354 s vs w6 0,348 vs w8 0,348; N=13 w1 9,08 vs w6 10,04). Ou seja, **7 workers não compram tempo em N=12 e multiplicam a memória por ~7**.
- EXACT/`sym`/1–6 workers foram interrompidos em 320–600 s, antes da faixa de 180–200 min. O registro original é o único job permitido a correr 200 min, portanto o único a chegar ao OOM. Isso é um efeito de **orçamento/duração**, não prova de que EXACT/`sym` sejam menos intensivos em memória.
- N=11 (1,16 s) e N=13 (9,08/10,04 s) não exercitam a mesma duração; N=12 é penhasco não monotônico (11 → 12 → 13), sem explicação fechada.

---

## 6. O que ainda falta medir (e como)

1. **A/B `cache_repertoires=False` — concluído:** pico de árvore 688,5 MB (150,7 s) vs 8382,8 MB (210,6 s) com cache habilitado, mesma carga/7 workers; nenhum dos dois produziu φ na janela (rc=124 por `timeout`). Isso separa os caches de repertório do resto do consumo, mas não mede o que resta quando o cache já é pequeno (H2/H3 em escala de 200 min).
2. **Per-worker `pyphi.cache.info()`** (nbytes/evictions) via initializer/exporter em loky, para saber se os caches ou o alocador dominam.
3. **Log por par** de `(cause_state, effect_state)`: quantos pares, qual entrou no finder rápido e qual caiu na varredura exaustiva, com RSS do pai por fase.
4. **`max_tasks_per_child`**: experimento com worker reciclado (se possível via joblib/loky direto, já que o PyPhi não expõe) para ver se o RSS por worker zera a cada N tarefas.
5. **Perfil de 200 min** com amostragem a 15 s gravada (não só marcos), para reconstruir a curva real e identificar restarts de worker (queda de RSS com n_procs constante).
6. **Memória exclusiva vs compartilhada**: `PSS`/`USS` por processo (`/proc/<pid>/smaps_rollup`) em vez de soma de RSS.

---

## 7. Recomendações práticas para o harness

### 7.1 Imediatas (sem depender de upstream)

1. **Não use 7 workers para N=12.** Para N≤13 o paralelismo não reduz wall (dados anteriores); 7 workers multiplicam a memória por ~7. Use `workers=1` (sequencial) ou 2–3, e trate N=12 como "fora do orçamento" até haver resultado.
2. **Orçamento duro e veredito explícito:** `timeout 900` (ou o orçamento declarado) e grave `status=timeout/killed` com elapsed/RSS da árvore. Nunca escreva φ=0 para timeout/OOM.
3. **Limite de caches por processo:** `infrastructure.memory_ceiling_bytes=2000000000` (2 GB) e/ou `infrastructure.cache_repertoires=False`. Ressalva: isso limita **caches**, não todo o RSS; valide com o A/B.
4. **Cap de workers por env:** `PYPHI_PARALLEL_WORKERS=2` (ou override `infrastructure.parallel_workers`), sem editar código.
5. **Uma execução N=12 por vez.** A máquina tem 52 GB e carga externa (loadavg 10–15); 7 workers × ~1–2 GB + pai + serviços é frágil. Evite concorrer com outros jobs PyPhi.
6. **Telemetria do harness:** a cada 10–15 s grave `n_procs`, RSS e **PSS/USS** por processo, `memory.current`/`memory.peak` do cgroup, CPU time por processo, e `pyphi.cache.info()` no fim (pai). Grave a curva contínua, não só marcos. Registre o commit PyPhi (`2.0.0rc5.dev74+ga01f8e9e`) e a versão de joblib/loky.
7. **Partial por fase, não só no SIGTERM:** grave o SIA de cada (cause,effect) par assim que terminar, para não perder tudo se o worker for morto. O `PARTIAL_OUT` atual só dispara no SIGTERM do pai e reporta RSS do pai.
8. **Considere recorte/estado explícito** em vez de "N=12 genérico": menos nós, subconjunto de mecanismos/purviews ou coarse-graining pré-registrado, com `n_eff` e hash da TPM. CES completo N=10/12 não é operação padrão nos orçamentos medidos.

### 7.2 Se N=12 precisar rodar

- Rode em janelas curtas com watchdog e persista par a par; se um worker for morto, o harness deve reprocessar só a fase, não o job inteiro.
- Compare `UPPER_BOUND` vs `EXACT` no mesmo N=12 com o mesmo orçamento e a mesma telemetria; os dados atuais não permitem afirmar qual usa menos memória (ambos foram cortados por tempo).
- Antes de prometer estabilidade, pinar a versão e rodar em isolamento (sem os ~11–15 de loadavg). A versão é release dev; o CHANGELOG upstream (main) traz acelerações de complexity (O(4^n) Dinkelbach–DP, 18 unidades em 4,5 min a 732 MB RSS, "row-budgeted streaming") que podem não estar no dev74 — upgrade é hipótese a re-medir, não correção garantida.

---

## 8. Rascunho de issue upstream (inglês, para `wmayner/pyphi`)

> **Title:** OOM (SIGKILL -9) in N=12 SIA with `mip_search="UPPER_BOUND"` and 7 workers: per-worker RSS growth, no worker recycling, no aggregate memory cap
>
> **Environment:** PyPhi 2.0.0rc5.dev74+ga01f8e9e (dev), Python 3.13, Linux 6.6, 12 vCPU, 52 GB RAM, no cgroup limit (`memory.max=max`), joblib/loky versions: <fill>. `compute="sia"`, `formalism="IIT_4_0_2026"`, ring TPM `next_i = x_{i-1} XOR x_{i+1} XOR x_i` with inversion noise ε=0.1, state `000000000000`.
>
> **Minimal reproduction:** `bench_n.py 12 UPPER_BOUND 7 self` with `COMPUTE=sia` (config overrides: `infrastructure.parallel=True`, `infrastructure.parallel_workers=7`, `formalism.iit.mip_search="UPPER_BOUND"`). With a 200-minute budget, the process tree grows 25.3 GB (30 min) → 21.5 GB (60 min) → 27.1 GB (120 min) → 40.3 GB (180 min) and the worker is SIGKILL(-9) at 200.58 min (`joblib.externals.loky.process_executor.TerminatedWorkerError`, exit codes `{SIGKILL(-9)}`). A 210-second run shows the parent at 81 MB RSS while the 7 workers sit at 1.1–1.6 GB each (tree ~8.4 GB, plateau after ~3 min).
>
> **Expected:** bounded memory (or completion within budget). **Actual:** OOM kill; no φ produced. `rc=1`, `TerminatedWorkerError`.
>
> **Additional observations:** (a) N=11 finishes in 1.16 s, N=13 in 9.08/10.04 s, N=19 raises a repertoire-size error — N=12 is a non-monotonic cliff; (b) `memory_ceiling_percentage`/`memory_ceiling_bytes` appear to govern only in-memory caches, per process, not process RSS or the sum across workers; (c) the loky executor is reused without `max_tasks_per_child`, so workers are long-lived; (d) `collect_chunk_futures` accumulates every chunk result in the parent before the reducer; (e) N=12 has 4 tied cause-spec candidates × 1 effect-spec, so the SIA may run up to four full partition sweeps.
>
> **Suggestions:** (1) recycle workers (`max_tasks_per_child`) or cap per-worker memory; (2) add a cgroup-aware aggregate memory budget across parent+workers; (3) stream/incrementally reduce chunk results instead of holding them all; (4) document that `memory_ceiling_*` does not bound RSS; (5) investigate the N=12 non-monotonicity and the fallback to exhaustive partition enumeration; (6) if available, note whether the O(4^n) DP / row-budgeted streaming in newer main changes this.

**Nota:** a busca API no GitHub (`search/issues?q=repo:wmayner/pyphi+<termo>`) retornou 0 issues para `OOM`, `loky` e `UPPER_BOUND`, e 3 para `memory` (nenhuma relacionada a OOM/loky; uma é "The PyPhi package may have CPU leaking", #28, aberta). Não há issue existente a citar; este rascunho é novo. Não foram inventados números/URLs de issue.

---

## 9. O que foi verificado e o que não foi

**Verificado (execução/arquivo):**
- Registro contínuo: 4 marcos, 25.341,2 / 21.547,0 / 27.086,1 / 40.256,9 MB, `rc=1`, SIGKILL(-9), 12035,0 s, 200,58 min.
- Código PyPhi: linhas e comportamentos citados em 4.1–4.5 (leitura direta dos arquivos instalados).
- `_kernels.enabled()` e `_kernels.supports()` = True para N=10–13; `system_applicable` com `DIRECTED_SET_PARTITION`/GID; 4 cause_specs × 1 effect_spec para N=12.
- Curva de 210 s (pai 81,5 MB; workers 1,09–1,63 GB; tree 8,38 GB).
- A/B de cache: `cache_repertoires=False` pico 688,5 MB (150,7 s) vs True 8382,8 MB (210,6 s), mesma carga/7 workers; nenhum produziu φ (rc=124).
- Busca de issues GitHub (API) sem resultados para OOM/loky/UPPER_BOUND.
- Hashes da seção 1.

**Não verificado / não afirmado:**
- RSS em 200,58 min (não amostrado) e a forma da curva entre marcos.
- Se H1/H2/H3 são a causa dominante; o A/B de caches e o log por par não estão concluídos nesta auditoria.
- Que EXACT/`sym`/menos workers usem menos memória por unidade de tempo (foram cortados por tempo).
- Que o upgrade para main/resolve o problema (não testado).
- Os valores `1800,06 s / 558,2 MB` (não encontrados; não são medições).
- Qualquer φ de N=12 (não houve resultado).

---

## 10. Comandos de reprodução

```bash
PY=/content/venvs/pyphi/bin/python
cd /content/omnimind-native/docs/reports_runtime/audits_20261221_22/iit_exp_20261223

# Job original (sem orçamento de saída; use timeout operacional)
COMPUTE=sia PYPHI_WELCOME_OFF=1 $PY bench_n.py 12 UPPER_BOUND 7 self

# Curva fina (monitor externo a cada 5 s na árvore)
#   monitor: ps -eo pid,ppid,rss,cmd --forest / ou /proc/<pid>/status
#   acompanhe: PID do bench, filhos recursivos, soma de VmRSS (e PSS em smaps_rollup)

# A/B de cache (mesma carga, caches de repertório desligados)
#   variante de bench_n.py com "infrastructure.cache_repertoires": False
COMPUTE=sia PYPHI_WELCOME_OFF=1 $PY /tmp/bench_n_nocache.py 12 UPPER_BOUND 7 self

# Limite de caches por processo (não é limite de RSS)
#   adicionar "infrastructure.memory_ceiling_bytes": 2000000000 ao override

# Referências rápidas
$PY - <<'PY'
import os; os.environ["PYPHI_WELCOME_OFF"]="1"
import pyphi
from pyphi.formalism.iit4 import _kernels, _upper_bound_mip, _system_mip
print("kernels:", _kernels.enabled())
print("cfg:", pyphi.config.infrastructure.parallel_workers,
      pyphi.config.infrastructure.memory_ceiling_percentage,
      pyphi.config.infrastructure.cache_repertoires,
      pyphi.config.infrastructure.cache_potential_purviews,
      pyphi.config.formalism.iit.shortcircuit_sia)
PY
```
