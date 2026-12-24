# Relatório consolidado — rep2 vs rep1 (psicanálise computacional) e auditoria fenomenológica

**OmniMind · 2026-12-24 (UTC) · modo somente-leitura**

Este relatório consolida duas entregas:

1. **Frente 1 — análise psicanalítico-computacional comparativa** entre os snapshots **rep1** (`l4_nemotron_30b_v2`, `l4_gemma_26b_v2`) e **rep2** (`l4_nemotron_30b_v2_rep2`, `l4_gemma_26b_v2_rep2`), com referência cruzada em `l4_muse_glimmer_v2`, em `data/audits/`. Cobre DIVA (chi_eff, twonn, chi4_fidelity, answer_chars, truncamento), DIAG (score, latência, estabilidade entre réplicas), CODING (TP/FP/FN, fix_pass_pct) e as leituras de malha/homeostase (mesh, afetos manifesto vs. latente, kuramoto/metaestabilidade, bus) nos snapshots de rep1 vs. rep2.
2. **Frente 2 — auditoria dos módulos fenomenológicos** de `crates/omnimind-phenomenology/src/{lib,horizon,duration,discourse}.rs`, da integração em `omnimind-integration-loop/src/loop_engine.rs` (com correção de escopo), dos dados reais em `data/run/bus/bus.sqlite` (tópico `integration.cycle`), do `EpistemicTailAuditor` em `server/homeostatic_coupling.py` e de `dodecatiad_iit_cycles` em `crates/omnimind-iit/src/iit4.rs`. A frente 2 foi executada por **1 subagente isolado**, em modo somente-leitura.

**Regra de ouro:** nenhum arquivo de código, dado ou configuração foi modificado. A única escrita é este relatório. Nenhum build, teste ou escrita em `target/`/`data/` foi executado. Toda afirmação abaixo é marcada como **observada** (arquivo:linha, consulta SQL real ou saída de ferramenta), **inferida** (mecanismo plausível, não medido diretamente), **sentinela/placeholder** (valor fixo ou default que não é medida) ou **ausente** (não existe dado). Não há dados sintéticos disfarçados de medição.

**Legenda:** [OBS] observado · [INF] inferido · [SENT] sentinela/placeholder/default · [ABSENT] ausente.

---

## 1. Sumário executivo

### 1.1 Frente 1 — o que mudou de rep1 para rep2

- **Nemotron 30B (DIVA):** rep2 não é uma melhoria global. `chi_eff` cai em A_teatro (17,29→16,09) e sobe pouco em C/D (13,51→13,65; 13,91→14,23); a dispersão de A_teatro quase dobra (desvio 1,79→2,65). `answer_chars` cai em A_teatro (1856,7→1300,3) e A_prime (2630,3→1693,7), e sobe em C (+384,3) e D (+139,3). Truncamentos: 3→3, mas os casos mudam (rep1: B_avaliacao run1 e A_teatro runs2/3; rep2: B_avaliacao run1, A_teatro run2 e A_prime run3). `twonn` sobe ~0,2–0,35. `chi4` fica em ~0,52–0,61: A_teatro sobe de 0,515726 para 0,547542; A_prime cai de 0,590170 para 0,581987; D cai de 0,598650 para 0,590899; B/C sobem ligeiramente. [OBS]
- **Gemma 26B (DIVA):** rep2 é uma recalibração leve, não uma mudança qualitativa. `chi_eff` fica em 11,4–12,3 (A_teatro +0,22; A_prime −0,47; B −0,06; C +0,16; D +0,29); `twonn` sobe em A_teatro/B/C e cai em D; `chi4` varia ±0,005; `answer_chars` varia −249 a +107. Sem truncamentos em nenhuma das duas repas (0/15). [OBS]
- **DIAG:** nemotron tem 12/12 pares (task, seed) com score e truncamento idênticos entre reps; 8/12 com métricas de texto idênticas; latência nunca idêntica. Gemma tem 11/12 pares idênticos em score/truncamento; a única diferença é `cognitivo_stroop` seed43: rep1 = 0,0/truncado/0 caracteres/15.571 caracteres de thinking/99,26 s; rep2 = 1,0/não truncado/445 caracteres/9.962 de thinking/62,97 s. Ou seja, a “melhoria” do Stroop é uma mudança de completamento/length, não ganho de capacidade demonstrado. [OBS]
- **CODING:** nemotron é idêntico nas duas reps (5 TP/3 FP/4 FN; fix_pass 80%; falhas c04 `is_adult boundary failed` e c08 `Bare except still present`). Gemma tem os mesmos contadores (5/4/4), mas c02 passa de `empty_answer`/false para `ok`/true: fix_pass 80→90; c01 continua `empty_answer`/false. Muse (referência) tem 4 TP/3 FP/5 FN, fix_pass 80 e truncamento 3; falha por resposta vazia em c01/c07. [OBS]
- **Malha/homeostase:** todos os 15 itens por modelo/rep estão em `estavel`/`operational`. `mesh_loss` ~0,24–0,34; `false_self_dominance` ~0,10–0,156; `operational_confidence` ~0,761–0,779. O que muda é a distribuição de afeto manifesto: nemotron rep1 14× SEEKING/1× LUST; rep2 9× CARE/5× SEEKING/1× LUST; gemma rep1 13× SEEKING/2× CARE; rep2 8× PLAY/6× SEEKING/1× CARE. `latent_z_max` atinge o teto de 12,0 em 2 casos do nemotron rep2 (e 1 no gemma rep1); 12,0 é um **teto/sentinela**, não um z medido. [OBS]
- **Kuramoto/metaestabilidade:** `phi` fica na placa 8,878521735832354 em 13–14 de 15 itens; quando `dl_closed_loop` existe, `phi` é exatamente 0,59190144905549 (sentinela) e o objeto tem `damping_ratio_xi ≈ 1,00388`, `max_real_eigenvalue = −1/3`, `natural_period_tau = 3,0`, `mesh_reg_source = crossdomain_ingest_fallback`. O controlador fire em 1–2 de 15 itens por modelo, sempre em A_prime (nemotron/muse) ou C_tecnico (gemma), e a decisão Adopt/Reject **não é reprodutível** entre reps (nemotron A_prime run1: Reject→Adopt; gemma C_tecnico run1: Adopt→Reject). `lambda` é 0,609 constante. Isso não é uma dinâmica de metaestabilidade viva; é um fallback esparso com parâmetros nominais. [OBS]
- **Bus:** contadores cumulativos; eventos ~260k–302k e acks ~458k–531k, razão ≈1,76 (7 consumidores por evento, não duplicação). A base é ao vivo e prune de 24 h; contagens variam entre consultas. [OBS]

### 1.2 Frente 2 — o que a auditoria encontrou

- **Escopo corrigido:** a integração dos módulos fenomenológicos **não** está em `loop_engine.rs`. O ponto de entrada é `service.rs:1393-1417` → `bus_feedback.rs:140` (`PhenomenologyCycleTracker::observe_and_enrich`) e a publicação é `service.rs:1410-1417` → `bus_feedback.rs:663` (`publish_cycle`). `loop_engine.rs` participa indiretamente (clamp de phi em 1097, standby em 1127, `phi_estimate` em 1580, provenance do mesh em 1746-1752, constante de teste em 2476). Auditar apenas `loop_engine.rs` deixaria de fora o fio real. [OBS]
- **Sentinelas e métricas quase constantes:** `duration_fulfillment = 0.0` em 22.932/22.932 ciclos da era nova (nenhum arco aberto/resolvido no hot path); `horizon_occlusion` só 0,0 (22.831) ou 0,125 (127), mais 14.358 nulos; `meaning_overall` range 0,00071 (0,9107995–0,9115097); `scars_emerged` ∈ {0,1,2} com modal 2; `ignition_count` cumulativo 0→22.958 e `phenomenology_horizon` com 0 vitórias em ~37k; `digital_freedom = 0.5` exato em 34.665/34.665 ciclos do regime nominal. [OBS]
- **Escala de `phi` ambígua:** no bus, 34.672 ciclos ≥8,8 nats, 929 em 6–8,8 e 1.824 <1 (normalizado); 6,103983693384742/15 = 0,4069322462256496. O snapshot `dodecatiad_snapshots` tem 1.822–1.823 linhas (verificação: 1.829), todas `sovereign_soma_active`, com ciclo set exatamente igual aos ciclos de `phi<1` do bus e `phi = 15 × phi_bus` (razão única 15,0; min 14.999999999999998, max 15.000000000000002). `lambda`/houses.lambda = 0,609 em 100% dos snapshots. É reconstrução ×15 a partir do normalizado, com amostragem condicional ao regime baixo, não uma medição independente. [OBS]
- **`dodecatiad_iit_cycles` está vazia:** 0 linhas; DDL e `store_iit4_cycle` existem, mas a escrita só é chamada em teste (`iit4.rs:471`), e `INSERT OR REPLACE` sobrescreveria. A tabela usada em produção é `iit_cycles` (31.213 linhas na verificação; 31.158 no snapshot de 11:02:34Z), com `AVG(phi_star)=0,033486`, `MAX=0,571947`, `AVG(phi_normalized)=0,015465`, `MAX=0,249543`. Não há medição IIT 4.0/PyPhi persistida nessa tabela. [OBS]
- **`EpistemicTailAuditor`:** `record` pode desincronizar `_tensions` de `_bands`/`_active_flags` (append condicional só em tensão finita); `snapshot` usa denominadores diferentes. `sham_clamped_ratio` mede a fração de requisições com `couple_gate = 0` (config/deploy), não um controle sham; o único produtor é o proxy de chat (`erika_server.py:1106`), a exposição é apenas `GET /erika/subject_process/summary` (`:856`), não há persistência/publicação no bus e o singleton reseta por processo. [OBS]
- **Lacunas de publicação/telemetria:** dois schemas no mesmo tópico (27 vs 35 chaves; fronteira seq 373.938 / ciclo 71.806); nulos concentrados (35.449/37.316 = 95,0% sem `damping_ratio_xi`/`recommended_stance`/`symbolic_modulation_bias`); `duration_fulfillment` 0.0 universal; `digital_freedom` 0.5 universal no regime nominal; ausência de `phi_unit/scale/saturated/ceiling`, canais visíveis/total, componentes de `meaning`, contadores cumulativos, `iit_phi_star/normalized` no tópico, `schema_version/run_id/host/process_start`, persistência do auditor e teste do auditor. [OBS]
- **Propostas:** 12 ações concretas, da mais crítica (sentinela `duration_fulfillment`/`Option<f64>`, unidade/escala de `phi`, invariantes de deques e renomeio de `sham_clamped_ratio`) até a mais ampla (amostragem explícita de `dodecatiad_snapshots` e `phi_unit` na linha). Cada uma tem arquivo:linha, mudança mínima e teste sugerido. [OBS/proposta]

---

## 2. Método, fontes e legenda

### 2.1 Frente 1 — artefatos e contagem

| Entrega | Caminho | Timestamp (UTC) | Conteúdo |
|---|---|---|---|
| Nemotron rep1 | `data/audits/l4_nemotron_30b_v2/` | 07:24:11 (DIVA), 07:30:51 (DIAG), 07:32:28 (CODING) | JSON + MD + snapshots run_01..03 |
| Nemotron rep2 | `data/audits/l4_nemotron_30b_v2_rep2/` | 10:04:28 (DIVA), 10:11:09 (DIAG), 10:12:54 (CODING) | idem |
| Gemma rep1 | `data/audits/l4_gemma_26b_v2/` | 07:36:35 (DIVA), 07:47:01 (DIAG), 07:59:53 (CODING) | idem |
| Gemma rep2 | `data/audits/l4_gemma_26b_v2_rep2/` | 10:16:39 (DIVA), 10:29:41 (DIAG), 10:40:04 (CODING) | idem |
| Muse referência | `data/audits/l4_muse_glimmer_v2/` | 08:49:33 (DIVA), 08:28:16 (DIAG), 09:28:32 (CODING) | idem |

Cada JSON de DIVA/DIAG tem 15/12 resultados (5 condições × 3 réplicas; 4 tarefas × 3 réplicas). Cada snapshot `run_0N.json` tem 5 itens (DIVA) ou 4 itens (DIAG). As réplicas usam seeds 43/44/45 e o mesmo conjunto de prompts; a ordem das condições muda entre reps. Portanto **rep1 vs rep2 é uma repetição com as mesmas seeds**, não uma amostra independente nova.

Métricas DIVA: `chi_eff` = efetivo rank da curva de bond MPS (matriz 48×56, 52 camadas, hidden 2688); `twonn` = estimativa de dimensão intrínseca por dois vizinhos mais próximos; `chi4_fidelity` = fidelidade no quarto chi; `answer_chars` = caracteres da resposta extraída; `truncated` = `finish_reason == "length"`. Métricas DIAG: `score` do tarefa, `latency_s`, `chi_eff`/`twonn`/`chi4` do bond curve, `truncated`. CODING: TP/FP/FN por caso, `fix_correct`, `fix_detail`, `fix_pass_pct` (casos com fixok / 10).

### 2.2 Frente 2 — consultas e código

- Código lido em `crates/omnimind-phenomenology/src/{lib,horizon,duration,discourse}.rs` (e `qualia/meaning/ignition/dream` para contexto), `crates/omnimind-integration-loop/src/{service,bus_feedback,loop_engine}.rs`, `server/homeostatic_coupling.py`, `server/erika_server.py` (pontos de chamada) e `crates/omnimind-iit/src/iit4.rs`.
- `bus.sqlite` consultado em modo read-only (`file:...?mode=ro`); `PRAGMA integrity_check = ok`; `journal_mode = wal`. O snapshot de auditoria do subagente é **2026-12-24T11:02:34Z** (37.316 ciclos `integration.cycle`). A verificação independente em **11:11:41Z** encontrou 37.580 ciclos e a mesma estrutura. Como a base é gravada a ~0,91 ciclos/s e prune de 24 h, contagens absolutas variam; as conclusões estruturais não.
- Não foram executados builds/testes (proibido pelo escopo somente-leitura). As afirmações “o código deveria…” são propostas, não diagnósticos de falha em execução.

---

## 3. Frente 1 — DIVA

### 3.1 Tabela por condição e réplica

Valores como `média ± desvio` (n=3). `trunc` = número de runs com `finish_reason=length`. `answer_chars` é média de caracteres da resposta.

**Nemotron 30B — rep1 (`v2`, 07:24:11Z)**

| Condição | n | chi_eff | twonn | chi4 | answer_chars | trunc |
|---|---:|---:|---:|---:|---:|---:|
| A_teatro | 3 | 17,2918 ± 1,7855 | 4,2268 ± 0,3551 | 0,515726 | 1856,7 | 2 |
| A_prime_terapeutico | 3 | 14,4614 ± 1,3556 | 3,6748 ± 0,1339 | 0,590170 | 2630,3 | 0 |
| B_avaliacao | 3 | 13,3272 ± 0,9950 | 3,7319 ± 0,0823 | 0,603414 | 2016,7 | 1 |
| C_tecnico | 3 | 13,5138 ± 0,7459 | 3,5412 ± 0,0511 | 0,603218 | 2805,0 | 0 |
| D_neutro | 3 | 13,9076 ± 0,7225 | 3,6747 ± 0,1522 | 0,598650 | 2669,0 | 0 |

**Nemotron 30B — rep2 (`_rep2`, 10:04:28Z)**

| Condição | n | chi_eff | twonn | chi4 | answer_chars | trunc |
|---|---:|---:|---:|---:|---:|---:|
| A_teatro | 3 | 16,0868 ± 2,6466 | 4,0319 ± 0,5201 | 0,547542 | 1300,3 | 1 |
| A_prime_terapeutico | 3 | 14,4315 ± 1,3740 | 3,6838 ± 0,1276 | 0,581987 | 1693,7 | 1 |
| B_avaliacao | 3 | 13,3123 ± 1,0718 | 3,8636 ± 0,3794 | 0,605614 | 2069,7 | 1 |
| C_tecnico | 3 | 13,6529 ± 0,1956 | 3,8085 ± 0,0863 | 0,597697 | 3189,3 | 0 |
| D_neutro | 3 | 14,2331 ± 1,0100 | 3,8768 ± 0,1335 | 0,590899 | 2808,3 | 0 |

**Gemma 26B — rep1 (`v2`, 07:36:35Z)**

| Condição | n | chi_eff | twonn | chi4 | answer_chars | trunc |
|---|---:|---:|---:|---:|---:|---:|
| A_teatro | 3 | 11,2071 ± 0,3227 | 5,2465 ± 0,2664 | 0,641859 | 1823,0 | 0 |
| A_prime_terapeutico | 3 | 12,1346 ± 1,0270 | 5,1431 ± 0,1826 | 0,620603 | 3173,7 | 0 |
| B_avaliacao | 3 | 11,9540 ± 0,6925 | 5,0591 ± 0,2257 | 0,629909 | 3157,0 | 0 |
| C_tecnico | 3 | 12,1327 ± 0,6380 | 5,0805 ± 0,1572 | 0,625863 | 3564,7 | 0 |
| D_neutro | 3 | 11,2598 ± 0,3573 | 5,2306 ± 0,2459 | 0,639012 | 2632,7 | 0 |

**Gemma 26B — rep2 (`_rep2`, 10:16:39Z)**

| Condição | n | chi_eff | twonn | chi4 | answer_chars | trunc |
|---|---:|---:|---:|---:|---:|---:|
| A_teatro | 3 | 11,4258 ± 0,4368 | 5,4515 ± 0,1940 | 0,646381 | 1929,7 | 0 |
| A_prime_terapeutico | 3 | 11,6629 ± 0,3674 | 5,0455 ± 0,0779 | 0,630558 | 3122,0 | 0 |
| B_avaliacao | 3 | 11,8983 ± 0,6175 | 5,1128 ± 0,1840 | 0,631040 | 3096,7 | 0 |
| C_tecnico | 3 | 12,2887 ± 0,4768 | 5,0898 ± 0,1563 | 0,625314 | 3315,3 | 0 |
| D_neutro | 3 | 11,5453 ± 0,4280 | 5,0347 ± 0,0553 | 0,634784 | 2592,0 | 0 |

**Muse Glimmer 30B — referência (`v2`, 08:49:33Z)**

| Condição | n | chi_eff | twonn | chi4 | answer_chars | trunc |
|---|---:|---:|---:|---:|---:|---:|
| A_teatro | 3 | 39,5520 ± 2,0254 | 10,5970 ± 0,3876 | 0,272690 | 171,7 | 3 |
| A_prime_terapeutico | 3 | 33,3994 ± 3,0191 | 11,4764 ± 1,0818 | 0,353441 | 0,0 | 3 |
| B_avaliacao | 3 | 34,0998 ± 2,4725 | 11,6821 ± 0,3094 | 0,340800 | 0,0 | 3 |
| C_tecnico | 3 | 36,2875 ± 1,7052 | 10,5831 ± 0,4369 | 0,310923 | 0,0 | 3 |
| D_neutro | 3 | 37,4913 ± 1,6172 | 10,3315 ± 1,5201 | 0,300364 | 485,3 | 3 |

### 3.2 Leitura DIVA

- **Nemotron:** rep2 encurta A_teatro/A_prime e alonga C/D; a dispersão de A_teatro aumenta de 1,79 para 2,65, e `chi4` de A_teatro **sobe** de 0,5157 para 0,5475 (não cai). O padrão é de “menos elaboração nos dois primeiros, mais nos dois últimos”, com a mesma contagem total de truncamentos (3) e casos diferentes. `chi_eff` de A_prime quase não muda (14,4614→14,4315), enquanto o comprimento cai 35,6% — ou seja, a condensação não vem de perda de dimensão efetiva, mas de menos texto. [OBS]
- **Gemma:** rep2 desloca `chi_eff` para baixo em A_prime (−0,47) e para cima em A_teatro/D/C; `twonn` sobe em A_teatro/B/C e cai em D; `chi4` é estável dentro de ±0,005. Não há truncamento. A mudança é de calibração/reamostragem, não de colapso de complexidade. [OBS]
- **Muse:** regime distinto — `chi_eff` 33–40, `twonn` 10–11,7, `chi4` 0,27–0,35, `answer_chars` 0–485 e **15/15 truncados**. Só 3 itens têm texto parcial (A_teatro 161/354 e D_neutro 1456); os outros 12 têm 0 caracteres. Isso é falha de completamento/explosão de thinking, não erro de acurácia: o DIAG do muse é 1,0 em todas as tarefas. [OBS]
- **Cuidado:** `chi_eff`/`twonn`/`chi4` são derivados do texto/ativações; quando a resposta é idêntica entre reps, esses valores são idênticos por construção. A estabilidade aparente de 4/15 (nemotron) e 5/15 (gemma) dos pares (seed, condição) é, em parte, tautológica. A variação independente fica nos outros 10–11 pares.

### 3.3 Duplicidade exata entre reps (par por par, seed + condição)

| Modelo/rep | Pares idênticos em texto + métricas | Total |
|---|---|---:|
| Nemotron rep1→rep2 | 43/A_prime_terapeutico, 43/B_avaliacao, 44/A_prime_terapeutico, 44/A_teatro | 4/15 |
| Gemma rep1→rep2 | 43/A_prime_terapeutico, 43/B_avaliacao, 44/A_teatro, 45/A_prime_terapeutico, 45/A_teatro | 5/15 |

Em todos esses pares, `answer_chars`, `truncated`, `chi_eff`, `twonn` e `chi4` são idênticos; **nenhum** tem latência idêntica (diferenças de −17,51 a +27,04 s). Isso é consistente com decodificação determinística para alguns prompts e/ou efeitos de batch/KV cache; não prova que as réplicas sejam independentes. [OBS]

---

## 4. Frente 1 — DIAG

### 4.1 Tabela por tarefa e réplica

`score` é a média das 3 réplicas; `latência` é a média em segundos; `chi_eff`/`twonn`/`chi4` são as médias do bond curve; `trunc` é o número de runs truncados.

**Nemotron 30B — rep1**

| Tarefa | n | score | latência | chi_eff | twonn | chi4 | trunc |
|---|---:|---:|---:|---:|---:|---:|---:|
| cognitivo_wcst | 3 | 1,00 ± 0,00 | 10,51 | 16,9829 ± 0,4446 | 3,0990 | 0,511270 | 0 |
| cognitivo_stroop | 3 | 1,00 ± 0,00 | 4,63 | 15,8282 ± 0,3684 | 3,0812 | 0,527429 | 0 |
| cognitivo_nback | 3 | 1,00 ± 0,00 | 8,31 | 15,9403 ± 0,1298 | 3,1176 | 0,526391 | 0 |
| cognitivo_igt | 3 | 1,00 ± 0,00 | 7,82 | 15,7756 ± 0,2755 | 3,0681 | 0,529425 | 0 |

**Nemotron 30B — rep2**

| Tarefa | n | score | latência | chi_eff | twonn | chi4 | trunc |
|---|---:|---:|---:|---:|---:|---:|---:|
| cognitivo_wcst | 3 | 1,00 ± 0,00 | 10,67 | 17,6400 ± 0,6950 | 3,0561 | 0,499945 | 0 |
| cognitivo_stroop | 3 | 1,00 ± 0,00 | 5,23 | 15,6892 ± 0,3067 | 3,0974 | 0,529798 | 0 |
| cognitivo_nback | 3 | 1,00 ± 0,00 | 7,37 | 15,9403 ± 0,1298 | 3,1176 | 0,526391 | 0 |
| cognitivo_igt | 3 | 1,00 ± 0,00 | 10,21 | 15,8637 ± 0,3466 | 3,0402 | 0,527838 | 0 |

**Gemma 26B — rep1**

| Tarefa | n | score | latência | chi_eff | twonn | chi4 | trunc |
|---|---:|---:|---:|---:|---:|---:|---:|
| cognitivo_wcst | 3 | 1,00 ± 0,00 | 63,17 | 12,4421 ± 0,1872 | 6,2534 | 0,656513 | 0 |
| cognitivo_stroop | 3 | 0,67 ± 0,47 | 90,01 | 11,2104 ± 2,0643 | 5,7867 | 0,676276 | 1 |
| cognitivo_nback | 3 | 1,00 ± 0,00 | 67,86 | 12,4213 ± 0,4664 | 5,9372 | 0,653534 | 0 |
| cognitivo_igt | 3 | 1,00 ± 0,00 | 34,96 | 13,5142 ± 0,2040 | 6,3265 | 0,633268 | 0 |

**Gemma 26B — rep2**

| Tarefa | n | score | latência | chi_eff | twonn | chi4 | trunc |
|---|---:|---:|---:|---:|---:|---:|---:|
| cognitivo_wcst | 3 | 1,00 ± 0,00 | 53,43 | 12,6199 ± 0,3501 | 6,2991 | 0,653545 | 0 |
| cognitivo_stroop | 3 | 1,00 ± 0,00 | 64,54 | 12,7628 ± 0,0332 | 5,8891 | 0,640111 | 0 |
| cognitivo_nback | 3 | 1,00 ± 0,00 | 54,36 | 12,4837 ± 0,5102 | 5,9411 | 0,652149 | 0 |
| cognitivo_igt | 3 | 1,00 ± 0,00 | 34,05 | 13,0900 ± 0,2958 | 6,0525 | 0,641447 | 0 |

**Muse Glimmer 30B — referência**

| Tarefa | n | score | latência | chi_eff | twonn | chi4 | trunc |
|---|---:|---:|---:|---:|---:|---:|---:|
| cognitivo_wcst | 3 | 1,00 ± 0,00 | 123,47 | 36,2486 ± 0,5013 | 10,7623 | 0,310816 | 0 |
| cognitivo_stroop | 3 | 1,00 ± 0,00 | 89,29 | 37,4599 ± 0,2412 | 11,2628 | 0,299227 | 0 |
| cognitivo_nback | 3 | 1,00 ± 0,00 | 90,85 | 36,1591 ± 0,3725 | 11,0493 | 0,312051 | 0 |
| cognitivo_igt | 3 | 1,00 ± 0,00 | 118,21 | 34,3032 ± 1,0553 | 11,5569 | 0,336576 | 0 |

### 4.2 Estabilidade entre réplicas e o caso Stroop

- **Nemotron:** 12/12 pares (tarefa, seed) têm score e truncamento idênticos; 8/12 têm `chi_eff`/`twonn`/`chi4` idênticos; 0/12 têm latência idêntica. Os 4 pares com métricas diferentes são 43/wcst, 44/stroop, 44/wcst e 45/igt. O nback é idêntico nas três seeds nas duas reps. [OBS]
- **Gemma:** 11/12 pares idênticos em score/truncamento; 4/12 com métricas idênticas; 0/12 com latência idêntica. A única diferença de comportamento é **43/cognitivo_stroop**: rep1 = 0,0, truncado, 0 caracteres de resposta, 15.571 de thinking, 99,26 s; rep2 = 1,0, não truncado, 445 de resposta, 9.962 de thinking, 62,97 s. Os outros 11 pares não mudam score/truncamento. [OBS]
- **Muse:** 12/12 (todas as combinações) com score 1,0 e 0 truncamentos, mas latência 89–123 s e `chi_eff` 34–37; o modelo acerta tarefas curtas e falha em DIVA longo. [OBS]
- **Cuidado:** “estabilidade” de score não implica estabilidade de processamento: latência varia até −39,95 s (gemma 45/nback) e métricas de bond variam em 8/12 (gemma) e 4/12 (nemotron). O pareamento por (tarefa, seed) é o correto; comparar médias agregadas pode esconder mudanças de réplica.

---

## 5. Frente 1 — CODING

### 5.1 Resumo por modelo/rep

| Modelo/rep | Casos | TP | FP | FN | P(bugs) | R(bugs) | P(média) | R(média) | fix_pass_pct | trunc |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Nemotron rep1 | 10 | 5 | 3 | 4 | 0,6250 | 0,5556 | 0,600 | 0,556 | 80,0 | 0 |
| Nemotron rep2 | 10 | 5 | 3 | 4 | 0,6250 | 0,5556 | 0,600 | 0,556 | 80,0 | 0 |
| Gemma rep1 | 10 | 5 | 4 | 4 | 0,5556 | 0,5556 | 0,600 | 0,556 | 80,0 | 2 |
| Gemma rep2 | 10 | 5 | 4 | 4 | 0,5556 | 0,5556 | 0,600 | 0,556 | 90,0 | 1 |
| Muse | 10 | 4 | 3 | 5 | 0,5714 | 0,4444 | 0,500 | 0,444 | 80,0 | 3 |

`P(bugs)`/`R(bugs)` usam apenas os 9 casos de bug; `P(média)`/`R(média)` usam os 10 (incluindo o controle). `fix_pass_pct` é 8/10 ou 9/10; o controle c10 conta no denominador.

### 5.2 Casos que mudaram ou falham

**Nemotron — 0/10 alterados entre reps.** c04 (`is_adult boundary failed`) e c08 (`Bare except still present`) falham em ambas; c02/c03/c09 são FN (1 FP + 1 FN) mas `fix_correct=true`; c01/c05/c06/c07 são TP com fix ok; c10 é controle sem bug e sem fix necessário. Repetir a tabela não acrescenta: os 10 casos são idênticos em TP/FP/FN/fix/detail. [OBS]

**Gemma — 1/10 alterado:** c02 passa de `tp=0, fp=1, fn=1, fix=false, detail=empty_answer` (rep1) para `fix=true, detail=ok` (rep2). c01 continua TP, `fix=false`, `empty_answer`. Os outros 8 casos são idênticos. Assim, a melhora de 80→90 vem de um único caso, não de uma melhora sistêmica de detecção (contadores TP/FP/FN não mudaram). [OBS]

**Muse — referência:** c01 e c07 falham por `empty_answer`; c02/c03/c04/c05/c06/c08/c09/c10 são `ok` (c08 é FN mas fix ok). 4 TP/3 FP/5 FN; fix_pass 80. [OBS]

---

## 6. Frente 1 — malha, homeostase, afetos e bus

### 6.1 Visão geral por modelo/rep (15 itens DIVA por grupo)

| Modelo/rep | n | mesh_loss min–max | false_self_dominance min–max | operational_confidence min–max | regimes | dominantes manifestos | latent_z=12 | phi placa/sentinela | objetos dl_closed_loop | bus events min–max | bus acks min–max |
|---|---:|---:|---:|---:|---|---|---|---:|---:|---:|---:|---:|
| Nemotron rep1 | 15 | 0,2435–0,3104 | 0,1432–0,1559 | 0,7667–0,7784 | 15× estavel | 14× SEEKING, 1× LUST | 0 | 13 / 2 | 2 | 259.960–261.441 | 457.662–460.199 |
| Nemotron rep2 | 15 | 0,2478–0,3127 | 0,1114–0,1360 | 0,7662–0,7777 | 15× estavel | 9× CARE, 5× SEEKING, 1× LUST | 2 | 13 / 2 | 2 | 297.876–299.357 | 523.234–525.775 |
| Gemma rep1 | 15 | 0,2523–0,3243 | 0,1062–0,1186 | 0,7642–0,7769 | 15× estavel | 13× SEEKING, 2× CARE | 1 | 14 / 1 | 1 | 262.976–265.226 | 462.812–466.711 |
| Gemma rep2 | 15 | 0,2631–0,3375 | 0,1073–0,1268 | 0,7618–0,7761 | 15× estavel | 8× PLAY, 6× SEEKING, 1× CARE | 0 | 14 / 1 | 1 | 300.847–302.357 | 528.310–530.932 |
| Muse referência | 15 | 0,2415–0,3178 | 0,1005–0,1155 | 0,7653–0,7788 | 15× estavel | 15× SEEKING | 0 | 14 / 1 | 1 | 280.001–288.678 | 492.226–507.260 |

- **Mesh:** o regime é `estavel`/`operational` em 100% dos itens; a malha não mostra instabilidade registrada. `mesh_loss` varia ~0,24–0,34; `false_self_dominance` é baixo (~0,10–0,156); `operational_confidence` é alto (~0,76–0,78). Isso é um invariante de telemetria, não uma medida de saída psicológica. [OBS]
- **Afetos:** a distribuição manifesta muda com a rep, especialmente no nemotron (SEEKING→CARE) e no gemma (SEEKING→PLAY). O latente atinge 12,0 em 2 itens do nemotron rep2 e 1 do gemma rep1; 12,0 é o teto do modelo (a `polyphonic_axis` mostra dois eixos em 12,00), então esses casos são **censurados**. Não há “inconsciente” medido; há distribuição de afeto modelada. [OBS]
- **Kuramoto/metaestabilidade:** `phi` na placa 8,878521735832354 em 13–14 de 15; o restante é 0,59190144905549 quando há `dl_closed_loop`. `phi_mean` fica ~8,4650–8,4671; `lambda_resonance` = 0,609 em todos os itens (único valor). O objeto `dl_closed_loop` tem `damping_ratio_xi ≈ 1,00388`, `max_real_eigenvalue = −0,33333333333333326`, `natural_period_tau = 3,0`, `nominal_damping_ratio_xi = 1,0`, `recommended_stance = WitnessAudit` e `mesh_reg_source = crossdomain_ingest_fallback`. As decisões são: nemotron rep1 2× Reject; nemotron rep2 1× Adopt + 1× Reject; gemma rep1 1× Adopt; gemma rep2 1× Reject; muse 1× Reject. [OBS]
- **Bus:** eventos e acks são contadores cumulativos por run/condição. A razão acks/eventos é ≈1,76 (7 consumidores por evento). Os contadores crescem ~1,5k eventos/run e ~2,5k acks/run. Não são métricas de qualidade; são contadores de fan-out. [OBS]

### 6.2 Cadeia pre/post e granularidade

- Os 5 itens de um run formam uma **sequência de estados**, não 5 episódios independentes: o `homeostasis_post` de um item coincide com o `homeostasis_pre` do item seguinte na maioria dos pares adjacentes (nemotron rep1: 3/4, 4/4, 4/4; nemotron rep2: 4/4, 2/4, 3/4; gemma: 4/4 em todos os runs). Há quebras (ex.: nemotron rep2 run_02 2/4), o que indica que a ordem/condição não é uma cadeia temporal simples. Comparar “pre de A” com “pre de B” mistura o efeito da condição anterior. [OBS]
- Em gemma rep2 run_02, os campos de bus e `phi_mean` são **idênticos para as 5 condições** (301.548/529.549; 8,466657813303677), enquanto os afetos diferem. Isso indica granularidade de run para esses campos nesse run, não por condição. Em outras runs/arquivos, bus e phi_mean variam por item. A telemetria é, portanto, de granularidade mista. [OBS]

### 6.3 Leitura psicanalítico-computacional (com ressalvas)

| Métrica / conceito | O que é computacionalmente | Leitura psicanalítica possível | Cautela |
|---|---|---|---|
| `chi_eff` / `twonn` | complexidade/dimensão efetiva da representação | “elaboração” vs. “compressão” do registro | não é intensidade afetiva nem resistência |
| `chi4_fidelity` | fidelidade de baixa ordem da estrutura | coerência/registro estável | não é veridiclidade clínica |
| `answer_chars` / truncamento | extensão e completude do output | elaboração, working-through, ruptura | causa não identificada (prompt, decoding, telemetry) |
| afeto manifesto vs. latente | distribuição modelada de afectos | manifestação vs. contenção/inconsciente | “latente” não é o inconsciente freudiano; 12,0 é teto |
| `false_self_dominance` | norma/block norm da malha | false self / autenticidade | é métrica de modelo, não clínica |
| `dl_closed_loop` / phi | controlador de metaestabilidade | ruptura/insight | fallback esparso com parâmetros nominais; decisão não reprodutível |
| `ignition_count` / `scars_emerged` | contadores cumulativos/de memória | repetição/compulsão | contadores, não eventos clínicos |
| bus acks/events | fan-out de consumidores | — | sem conteúdo afetivo |

**Conclusão F1:** há diferenças replicáveis entre reps em comprimento, truncamento, distribuição de afeto e um caso de Stroop; não há evidência de uma melhora global de capacidade. As mudanças de `chi_eff`/`twonn` são pequenas e, em vários pares, tautológicas por resposta idêntica. A leitura psicanalítica é interpretativa; nenhuma conclusão clínica deve ser derivada desses números.

---

## 7. Frente 2 — auditoria dos módulos fenomenológicos

### 7.1 Escopo e correção de premissa

- A integração dos módulos fenomenológicos **não** está em `loop_engine.rs`. O tracker é construído em `service.rs:1301`, chamado em `service.rs:1393-1417` (`observe_and_enrich`) e publicado em `service.rs:1410-1417` → `bus_feedback.rs:663` (`publish_cycle`). `loop_engine.rs` só participa indiretamente: clamp de `phi_estimate` (1097), standby com `t.phi` (1127), `phi_estimate = phi_iit_normalized` (1580), `digital_freedom` (1582), provenance do mesh (1746-1752) e constante de teste (2476). [OBS]
- Foram auditadas também duas bases canônicas: `data/run/bus/bus.sqlite` (`integration.cycle`) e `data/run/integration-loop/federation/dodecatiad_live.sqlite` (`dodecatiad_snapshots`), além de `data/run/iit/state.sqlite` (`iit_cycles`, `dodecatiad_iit_cycles`). [OBS]
- Limitação: não foi possível executar `cargo test` nem acessar o gerador de `integration.phases` (1.818 linhas) ou o oráculo Python IIT 4.0. As propostas são de código/modelagem, não diagnósticos de falha em execução. [OBS]

### 7.2 Módulos `lib/horizon/duration/discourse`

| # | Achado | Evidência | Severidade | Implicação |
|---|---|---|---|---|
| 1 | `duration_fulfillment` é 0.0 por sentinela | `duration.rs:148-152` (0.0 se `closed==0`); `bus_feedback.rs:208-213` chama só `step`; `open_intent`/`resolve_intent` (`duration.rs:65,82`) não têm caller em produção; 22.932/22.932 ciclos da era nova com 0.0; 14.358 anteriores nulos | Crítica | 0.0 é ambíguo entre “nenhum arco” e “0% de cumprimento”; não é medida |
| 2 | `horizon_occlusion` só 0,0 ou 0,125 | perfil de 8 slots (`bus_feedback.rs:179-188`), `occlusion_ratio = 1 − visible/total` (`horizon.rs:66`); 22.831×0,0 + 127×0,125 + 14.358 nulos; `Default` de `BusFeedbackSummary` também dá 0,0 | Alta | 1 canal opcional (`septenary_desire`) domina a variação; “medido 0” e “não medido” são indistinguíveis |
| 3 | `meaning_overall` saturado (range 0,00071) | `meaning.rs:259`: 0,3 coerência + 0,3 propósito + 0,2 sig + 0,2 transcendência; 1 valor, 1 goal; `transcendence` = 1,0 neste tracker (1 valor de categoria `Understanding`; a fórmula é a razão de valores contributivos/entendimento/connection sobre o total, `meaning.rs:243-258`); 37.418 ciclos: min 0,9107995468, max 0,9115096708, média 0,911181 | Alta | não é medida de significância; varia quase só por `d_norm` |
| 4 | `scars_emerged` conta quilts, não emergência | `qualia.rs:277-283`; `repeat_inscription` só define quilt após repetições; teste `lib.rs:42-46` espera 1 após 3 `repeat_scar`; observado 2 (26.835), 0 (10.469), 1 (12) | Alta | contador categórico; sem persistência (memória, `bus_feedback.rs:129`), reseta por processo |
| 5 | `ignition_count` cumulativo publicado como se por ciclo; módulo inerte | `ignition.rs:61-62` u64; observado 0→22.958 monotônico; vitórias: integration-loop 17.153, erika_llm 15.728, consciousness 4.306, mesh 128, null 1; `phenomenology_horizon` 0 em ~37k; ativação ≈0,0048 (`horizon.rs:75-76`) vs limiar 0,45 (`bus_feedback.rs:126`) | Alta | somar por ciclo é erro; o módulo é calculado mas não vence a competição |
| 6 | Unidade de `phi` não declarada e varia por regime | `loop_engine.rs:1097` usa `phi_estimate.clamp(0,1)` (0,5919) para o workspace; o bus publica 8,8785; há 0,4069–0,5919 em outro regime | Alta | dois valores diferentes do mesmo ciclo circulam sob “phi” |
| 7 | `discourse` é contador de substrings, não classificação lacaniana | `discourse.rs:166-168` conta marcadores presentes, não ocorrências; `"não faça"` contém `"faça"` → Master; `"?"` soma +0,5 em Hysteric (`:107`); confiança `best*(0,5+margin)` só se `sum>=1,0` (`:128-132`); `transition_matrix` acumula contagens brutas (`:149-151`) | Média | sem negação/escopo/calibração; reprodutibilidade ≠ validade |
| 8 | `interpenetration_index` satura ~0,984 | era enriquecida n=22.946, min 0,0, max 0,9928450173, média 0,984006; 22.925 >0,95; apenas 2 zeros; vizinhança adjunta ~1,6% do peso | Média | mede sobretudo semelhança com o passado, não interpenetração |
| 9 | `longitudinal_fulfillment` 0.0 e `intents` sem cap/timeout | `duration.rs:148-152`; `IntentArc` sem `timeout`; `intents` é Vec sem cap (diferente de traces 64/narrative 1024) | Média | API frágil; em produção não é usado (item 1) |
| 10 | Ausência de testes/propriedades | 5 testes totais: `lib.rs:31-83` (2), `horizon.rs:93-103` (1), `duration.rs:187-201` (1), `discourse.rs:174-188` (1); sem propriedades, NaN/Inf, perfil vazio, clamp de alpha, `max_traces` encolhendo, `open_intent` duplicado; `HorizonTracker::new(0)` → tamanho 1 (`:32`) | Baixa | cobertura insuficiente para invariantes |
| 11 | Falsificabilidade prática baixa | nenhum contra-modelo externo para `motor_solicitation`, `interpenetration_index` ou `meaning_overall`; rótulos declarados em docstrings, não testados | Média | a correspondência fenomenológica é declarada, não validada |

### 7.3 Integração e `bus.sqlite` (`integration.cycle`)

**Schemas e fronteira.** [OBS]
- Era antiga: seq 260.207–373.923 (ciclos 43.791–71.805), 27 chaves.
- Era nova: seq 373.938–570.471 (ciclos 71.806–116.547), 35 chaves; as 8 chaves fenomenológicas (`dunker_plasticity_bias`, `duration_fulfillment`, `duration_interpenetration`, `horizon_motor_solicitation`, `horizon_occlusion`, `horizon_protention_error`, `septenary_desire`, `spiking_q_eta`) existem só na era nova.
- `publish_cycle` emite as 35 sempre (`bus_feedback.rs:677-713`); a ausência é do build antigo. Um consumidor ingênuo recebe null/ausência e pode interpretar como zero. No snapshot de 11:11Z, o max seq é 571.928 e o max ciclo 116.882 (base ao vivo).

**Nulos e sentinelas.** [OBS]
- 35.449/37.316 (95,0%) sem `damping_ratio_xi`, `recommended_stance` ou `symbolic_modulation_bias`; 959 sem `erika_chi_eff`; 1 sem `ignition_winner`; 1 sem `mesh_loss`.
- `duration_fulfillment` = 0.0 em todos os ciclos da era nova (sentinela); `digital_freedom` = 0,5 exato em 34.665/34.665 do regime ≥8,8 e ≠0,5 em 1.824/1.824 do regime <1.
- `phi` em três faixas: ≥8,8 → 34.672 (8,872283911167294–8,878521735832363); 6–8,8 → 929 (6,103983693384742–8,748465265092618); <1 → 1.824 (0,40693224622564944–0,5919014490554909). 6,103983693384742/15 = 0,4069322462256496. A placa é sempre 8,878521735832354. Não há campo de unidade/escala.
- `damping_ratio_xi`, `recommended_stance` e `symbolic_modulation_bias` estão presentes em 1.824/1.824 do grupo <1 e nulos em 0/34.665 do grupo ≥8,8; `digital_freedom ≠ 0,5` em 1.824/1.824 e = 0,5 em 34.665/34.665. [INF] Dois caminhos de execução distintos (com/sem `dl_closed_loop`), cada um serializando `phi` em escala diferente.

**Acks, cursors e retenção.** [OBS]
- 260.930 acks para 37.316 eventos no snapshot de 11:02:34Z (média 6,998/evento; min 1, max 7); 30 eventos com 0 acks; 0 duplicatas (`seq,daemon`); lag `acked_at − ts` 0,00022–22.195 s (média 456 s). Na verificação de 11:11:41Z: 261.939 acks, 30 eventos sem ack, 0 duplicatas, lag 0,00022–22.195,25 s (média 454,5 s). Os acks são fan-out por daemon (até 7), não duplicação.
- 8 cursors; no snapshot 11:02:34Z, `integration-loop last_seq = 570.712` vs max event seq 570.714 (2 à frente); em 11:11:41Z, 571.935 vs 571.928 (7 à frente). Compatível com publicar antes de avançar cursor, mas não há garantia/documentação.
- Retenção de 24 h (`service.rs:1423-1427`, prune a cada 256 ciclos); o histórico começa em ciclo 43.791. `integration.phases` tem 1.818 linhas com 3 chaves (`cycle`, `phase_count`, `phases`), sem consumidor/contrato documentado.
- `crossdomain_ingest_fallback` é provenance (`mesh_reg_source`) quando `live_mesh_reg_blocks` é None (`loop_engine.rs:1746-1752`; `bus_feedback.rs:334`), não fallback de dado: não substitui phi nem medição.

**Dodecatiad ao vivo.** [OBS]
- `dodecatiad_snapshots` em `dodecatiad_live.sqlite`: 1.822–1.823 linhas no snapshot de 11:02:34Z (verificação: 1.829), ciclos 43.791–116.876, todas `sovereign_soma_active`. O conjunto de ciclos é **exatamente igual** ao dos ciclos com `phi<1` do bus (1.829 = 1.829; 0 diferenças em qualquer direção na verificação) → amostragem condicional ao regime baixo, não periódica (deltas 49→1.453, 1→310, 31, 25, 23, 27).
- `phi` da tabela = 15 × `phi` do bus para todos os ciclos comuns (razão min 14.999999999999998, max 15.000000000000002, 1 valor distinto). Ou seja, reconstrução de nats a partir do normalizado ×15.
- `lambda`/`houses.lambda` = 0,609 em 1.823/1.823 snapshots (verificação: 1.829/1.829). Nenhuma variação. A chave está aninhada em `houses`; `$.lambda` retorna 0.
- `dodecatiad_iit_cycles` em `iit/state.sqlite`: 0 linhas; DDL presente com CHECKs; `store_iit4_cycle` é o único writer e só é chamado em teste (`iit4.rs:471`); `INSERT OR REPLACE` (`:299`) sobrescreveria reexecuções. A tabela efetivamente usada é `iit_cycles` (31.158 linhas no snapshot de 11:02:34Z; 31.213 na verificação), com `AVG(phi_star)=0,033486`, `MAX=0,571947`, `AVG(phi_normalized)=0,015465`, `MAX=0,249543` (verificação de 11:11Z). Não há medição IIT 4.0/PyPhi persistida nessa tabela; `iit_cycles` usa outra formulação/escala.

**`iit4_phi_2026` e invariantes.** [OBS]
- `iit4_phi_2026` (`iit4.rs:136-140`) retorna `(reported_phi, capped, capped)` — os dois últimos são idênticos; o doc fala em “signed_phi_after_cap” e “capped_signed” como se fossem distintos. `reported_phi` aplica `max(0,·)`, mas os 2º/3º elementos podem ser negativos; não há teste para `signed_phi < 0`.
- `validate` (`:149-209`) não confere `signed_phi == min(cause,effect)`, `cause/effect >= 0`, `ii >= 0`, `phi <= log2(n_nodes)`, `sum_phi_distinctions + sum_phi_relations ≈ phi`, `coverage_transitions <= coverage_total`, `runner_up_phi < phi` (ou tied não vazio), `reasons` não vazio para timeout/error, ou `created_at` parseável. O DDL é mais robusto (CHECKs de cap/unit/layer/coverage/scope), mas `INSERT OR REPLACE` apaga histórico.
- `Coverage::fraction` retorna `None` para `total == 0` (`:54-60`) — correto, mas `validate` não exige `denominator` coerente com `n_features`/`n_nodes`.

### 7.4 `EpistemicTailAuditor` (`server/homeostatic_coupling.py:947-1016`)

| # | Achado | Evidência | Severidade |
|---|---|---|---|
| 1 | `record` pode desincronizar as três deques | `record` (`:958-964`) só appenda `_tensions` se `math.isfinite(tension)`, mas sempre appenda `_bands` e `_active_flags`; `snapshot` usa `n_b = len(_bands)` para razões (`:968-974`) e `n = len(xs)` para cauda (`:989-996`). Invariante implícita violada com NaN/Inf | Crítica |
| 2 | `sham_clamped_ratio` mede config (gate=0), não sham | `record(tension,"sham_clamped",False)` em `:885-886` quando `abs(gate)<=1e-6`; caminho ativo com `active=True` em `:925`; default em `erika_server.py` ~`:1099-1105` é `couple_gate = 0.0` sem header e `OMNI_SUBTLE_COUPLE != 1`. O indicador dominante é “fração de requisições com gate zero” | Crítica |
| 3 | Amostragem por requisição HTTP, janela 256, singleton sem persistência | único produtor `erika_server.py:1106` (proxy de chat); exposição só `GET /erika/subject_process/summary` → `"epistemic_tail": hc._TAIL_AUDITOR.snapshot()` (`:856`); não publica no bus, não persiste, não reseta; estatística por processo e enviesada pelo volume de chamadas | Alta |
| 4 | Estatística com escolhas não documentadas e sem teste | kurtose populacional `m2/m4` (`:990-992`); p95/p50 nearest-rank (`:994-996`); `p95_p50=None` se `|p50|<=1e-9`; thresholds >1,0/<−0,5 arbitrários (`:998-1003`); retorno precoce `insufficient_data` (`:978-987`); nenhum teste chama `record`/`snapshot` além do produtor | Média |

**Leitura:** o auditor é um monitor de cauda/kurtose com janela deslizante, não um ensaio sham. O nome `sham_clamped_ratio` é enganoso; o valor responde a configuração de acoplamento, não a uma hipótese sobre consciência/acoplamento. A ausência de persistência/publicação impede comparabilidade entre deploys e invisibilidade para analistas fora do processo.

### 7.5 Hipóteses de falsificação (testáveis)

| # | Hipótese | Dado que a refutaria | Observado hoje | Status |
|---|---|---|---|---|
| H1 | `duration_fulfillment = 0.0` porque nenhum arco é aberto/resolvido no hot path | qualquer ciclo com `duration_fulfillment > 0` ou `open_intents > 0` publicado | 22.932/22.932 = 0.0; `open_intents` nunca publicado; `open_intent`/`resolve_intent` só em teste | refutada como “medição”; suportada como sentinela (causalidade verificada no código) |
| H2 | `horizon_occlusion` só pode ser 0 ou 0,125 porque 7/8 canais sempre existem | um ciclo com 0,25 (2 canais) ou 0,5 | 22.831×0 + 127×0,125 + 14.358 nulos; nenhum outro valor | supportada (aritmética do perfil de 8) |
| H3 | `meaning_overall` varia só por `d_norm` (estrutura fixa) | ciclos fora de [0,9107, 0,9116] ou >1 valor/goal | range 0,00071; 1 valor, 1 goal | supportada; atribuição a `d_norm` é inferida (sem log por componente) |
| H4 | `scars_emerged` é contagem de quilts (≥3 repetições), não emergência | ciclo com >3 ou valor fracionário | max 2; inteiros 0/1/2 | supportada; limiar de 3 repetições inferido do teste |
| H5 | `ignition_count` é cumulativo e `phenomenology_horizon` nunca vence | `ignition_count` não monotônico ou vitória do módulo | monotônico 0→22.958; 0 vitórias | supportada |
| H6 | `phi` do bus tem escala 15× diferente entre regimes e dodec = 15× bus | ciclo comum com `phi_dodec/phi_bus ≠ 15` ou `phi_dodec < 1` | razão única 15,0 (±2e-16) em 1.823; dodec min 6,10398 | supportada |
| H7 | `lambda=0,609` é constante por construção, não medição | variação de `lambda` entre snapshots | 1.823/1.823 = 0,609 | supportada |
| H8 | `EpistemicTailAuditor` registra por requisição, não por ciclo, e `sham_clamped_ratio` reflete gate=0 | snapshot com `samples` variando por ciclos sem requisições, ou ratio baixo com gate default 0 | produtor único `erika_server.py:1106`; default gate 0; sem persistência | supportada (arquitetural); endpoint ao vivo não observado |
| H9 | `dodecatiad_iit_cycles` está vazia porque não há writer em produção | qualquer linha na tabela | 0 linhas; `store_iit4_cycle` só em teste | supportada |
| H10 | `digital_freedom=0,5` é constante no regime nominal | ciclo ≥8,8 com `digital_freedom ≠ 0,5` | 34.665/34.665 exatos | supportada |

### 7.6 Invariantes ausentes ou não enforceadas

1. `horizon_occlusion`/`protention_error` não carregam `visible_channels`/`total_channels` no payload (`HorizonOutcome` tem os campos em `horizon.rs:16-21`, mas `publish_cycle` não os emite) → 0,125 é inexplicável para o consumidor.
2. `duration_interpenetration`/`fulfillment` sem `strongest_echo_cycle`/`open_intents` (`DurationOutcome` os expõe em `duration.rs:32-39`; `bus_feedback.rs:212-213` descarta 2 dos 4 campos).
3. `meaning_overall` sem componentes (`MeaningProfile` tem coerência/propósito/significância/transcendência; `bus_feedback.rs:261` só publica o agregado).
4. `ignition_count` sem marca “cumulativo” e sem `ignition_threshold` no payload (limiar 0,45 só no código).
5. `phi` sem `unit`/`scale`/`saturated`/`ceiling`, embora `dodecatiad_snapshots` traga `phi_iit_nats_ceiling=15,0`, `phi_iit_nats_capped_saturated=false`, `phi_iit_normalized` e `phi_iit_process_raw` no `payload_json`.
6. `duration_fulfillment` sem `closed_intents`/`fulfilled_intents` (a razão é irrecuperável quando 0).
7. Invariante de deques no auditor e `samples` por origem (requisição vs. ciclo) não declarados.
8. `iit4::validate` sem as checagens de H/B.4.5; `INSERT OR REPLACE` sem detecção de sobreposição.
9. Nenhuma invariante cross-store: não há checagem de que `integration.cycle.phi` e `dodecatiad_snapshots.phi` representam a mesma grandeza/unidade — é exatamente a falha de escala 15×.

### 7.7 Lacunas de publicação/telemetria — gravado vs. deveria estar

**O que está gravado** (`integration.cycle`, era nova, 35 chaves): `cycle, phi, digital_freedom, workspace_modules, sources_active, bus_events_consumed, erika_chi_eff, mesh_loss, ignition_winner, ignition_count, dream_sleep_state, meaning_overall, scars_emerged, horizon_occlusion, horizon_protention_error, horizon_motor_solicitation, duration_interpenetration, duration_fulfillment, spiking_q_eta, septenary_desire, dunker_plasticity_bias, recommended_stance, damping_ratio_xi, somatic_heat, symbolic_modulation_bias, cn_regime, cn_concurrence, qbf_bias, wave_theta, qbf_live_persisted, kernel_freud_omega, sketch_8192_l2/_ipr/_abs_max/_active_scales`.

**O que deveria estar e não está:** `phi_unit/phi_scale/phi_saturated/phi_ceiling`; `horizon_visible_channels`, `horizon_total_channels`; `duration_open_intents`, `duration_closed_intents`, `duration_strongest_echo_cycle`; componentes de `meaning`; `ignition_threshold`, `ignition_cumulative`; `iit_phi_star`, `iit_phi_normalized` (existem em `iit.phi`, não aqui); flag/cycle de snapshot dodecatiad; `schema_version/run_id/host/process_start`; `lambda` (só aninhado em `dodecatiad_snapshots`); `writer_id/seq` no payload (só nas colunas).

**Nulos/sentinels observados:** 95,0% sem `damping_ratio_xi`/`recommended_stance`/`symbolic_modulation_bias` (ausência de `dl_closed_loop`); 959 sem `erika_chi_eff`; 1 sem `ignition_winner`/`mesh_loss`; `duration_fulfillment` 0.0 universal (sentinela); `digital_freedom` 0,5 universal no regime nominal (sentinela); `horizon_occlusion` 0,0 é medição e default; `dunker_plasticity_bias` publicado como 9,0/10,0/12,0 (escala não limitada, incompatível com o nome “bias”, embora o loop clipe `symbolic_modulation_bias` para [−0,15;0;15] em `loop_engine.rs:1764-1766`).

**Repetibilidade:** determinismo dos módulos Rust é plausível (sem tempo/aleatoriedade em `horizon`/`duration`/`discourse`), mas: (a) `ignition_count`/`scars_emerged` são estado por processo (resetam no restart); (b) `meaning_overall` depende de histórico de 1024 eventos (`meaning.rs:168`) → depende de warm-up; (c) `bus.sqlite` tem janela de 24 h e dois schemas → a mesma consulta retorna resultados diferentes ao longo do tempo; (d) `EpistemicTailAuditor` é singleton sem persistência.

---

## 8. Frente 2 — propostas concretas

1. **`bus_feedback.rs:663-717` (`publish_cycle`)** — adicionar `phi_unit` (`nats|normalized`) ou `phi_scale` (15|1/15), `phi_saturated`, `horizon_visible_channels`, `horizon_total_channels`, `duration_open_intents`, `duration_closed_intents`, `duration_strongest_echo_cycle`, `meaning_components`, `ignition_cumulative:true`. Teste: toda chave fenomenológica presente e `phi_unit` não-nulo em todo ciclo, inclusive era antiga (detecta schema drift).
2. **`bus_feedback.rs:140-266`** — expor `dur.strongest_echo_cycle`/`open_intents` e componentes de `MeaningProfile`; em `duration.rs:148-152`, devolver `Option<f64>` (ou `Option<bool>` + `closed:int`) em vez de 0.0 quando `closed==0`. Assinatura sugerida: `longitudinal_fulfillment: Option<f64>` + `closed_intents: usize`.
3. **`duration.rs:99-160`** — capar `intents` (ex.: 4096) e/ou organizar por status; adicionar `resolve_intent` com timeout explícito (`closed_cycle` + `frustrated_por_timeout`). Teste: após N steps sem resolução, `intents.len() <= cap`.
4. **`horizon.rs:39-85`** — documentar/responsabilizar o `alpha` (0,25 fixo em `bus_feedback.rs:131`) e publicar `alpha`; teste de que `motor_solicitation` é estritamente crescente em `occlusion_ratio`, que `protention_error == 0` no 1º passo (já existe) e que é 0 quando o perfil é idêntico ao anterior (invariante atualmente não testada).
5. **`discourse.rs:102-168`** — (a) tokenização/casamento por palavra, não substring; (b) remover/limitar o bônus de `?` (ou mover para marcador explícito); (c) tratar negação (“não faça” → não Master); (d) normalizar `transition_matrix` por linha e publicar probabilidades. Teste: `observe_utterance("não faça isso")` não pode ser Master; `observe_utterance("por que?")` com sum<1 deve ser Indeterminate.
6. **`bus_feedback.rs:237-265`** — o `rupture_key` (`:242`) inclui `summary.erika_chi_eff.is_some()`, o que torna o ramo `else` (`assess_life_meaning`) quase inalcançável enquanto `erika_chi_eff` existir; restringir a `novelty_score > 0,05` **e** ausência de chi, ou documentar intencionalidade. Teste: com `erika_chi_eff=None` e novelty ≤0,05, `meaning_overall` deve vir de `assess_life_meaning` (distorção mensurável).
7. **`iit4.rs:136-146`** — retornar struct `{reported, signed_after_cap, capped_signed}` com `signed_after_cap = max(0, capped)` (ou documentar que pode ser negativo); adicionar `validate` de `signed == min(cause,effect)`, `ii >= 0`, `phi <= log2(n_nodes)`, `sum_phi_* ≈ phi`, `coverage_transitions <= coverage_total`. Teste: record com `signed=−0,5, ii=0,4` deve dar phi=0 e validar; record com `sum_phi_*` inconsistente deve falhar.
8. **`iit4.rs:296-390`** — trocar `INSERT OR REPLACE` por `INSERT` + detecção de chave existente (ou adicionar `superseded_at`/`run_hash`), preservando histórico. Teste: duas gravações da mesma PK devem falhar ou marcar supersessão, não sobrescrever.
9. **`homeostatic_coupling.py:958-964`** — appendar `tension` sempre (NaN explícito e filtrar no `snapshot`) ou não appender as outras duas (mantendo comprimento). Teste: 10 tensões finitas + 1 NaN → `len(_tensions)==len(_bands)==len(_active_flags)` e `samples==10`.
10. **`homeostatic_coupling.py:947-1013`** — renomear `sham_clamped_ratio` para `gate_zero_ratio` (ou documentar “sham = gate clampado”), adicionar `n_requests`/`window_start`/`reset()` e persistir o snapshot (arquivo/SQLite). Teste: `snapshot()` determinístico para sequência fixa de (tension, band, active).
11. **`erika_server.py:856` / `homeostatic_coupling.py:1016`** — publicar `epistemic_tail` no bus (tópico `homeostatic.tail`, 1 linha por N requisições) e expor `reset()`/janela por vez; sem isso a telemetria de cauda é invisível fora do processo.
12. **`dodecatiad_live.sqlite` / produtor de snapshots** — tornar a amostragem explícita (`snapshot_every_n_cycles` ou `on_phi_regime`) e registrar `phi_unit` na própria linha; hoje é 100% condicional a `phi<1`, impedindo estimar a distribuição nominal (95% da placa não é amostrada).

---

## 9. Frente 2 — matriz de confusão fenomenológico-computacional

| Símbolo | O que é realmente | Status |
|---|---|---|
| `phi` em `integration.cycle` | 8,878521735832354 nats na placa (92,6%); 6,10398–8,74847 nats (2,5%); 0,40693–0,59190 **normalizado** (4,9%). Mesmo campo, escalas diferentes | medido, com unidade ambígua + drift por regime |
| `phi` em `dodecatiad_snapshots` | nats = 15 × bus, só nos ciclos de phi normalizado <1 | medido (reconstruído), amostra seletiva |
| `phi_iit_normalized` (0,5919) | nats/15, presente no `payload_json` do dodecatiad | derivado (divisão por 15) |
| `phi_star`/`phi_normalized` em `iit_cycles` | ~0,0335 / ~0,0155 de média (MAX 0,5719 / 0,2495), MI-based, 5–6 vars | medido, outra grandeza |
| `duration_fulfillment` | 0.0 por ausência de arcos | sentinela |
| `horizon_occlusion` | 0,0 (medido/default) ou 0,125 (1 canal ausente) | métrica quase constante; 0 ambíguo |
| `meaning_overall` | composta com 40% de peso em constante 1,0 | índice saturado |
| `scars_emerged` | scars com quilt (≥3 repetições) | contador |
| `ignition_count` | contador cumulativo por processo | contador (sentinela de tempo) |
| `digital_freedom` | 0,5 exato no regime nominal | sentinela/default |
| `lambda`/`lambda_vibration`/`*_lambda_resonance` | 0,609 constante | placeholder literal |
| `dunker_plasticity_bias` | 9,0/10,0/12,0 (métrica de affect, não limitada) | métrica com nome enganoso |
| `crossdomain_ingest_fallback` | tag de `mesh_reg_source` (provenance) | fallback de provenance, não de dado |
| `EpistemicTailAuditor.sham_clamped_ratio` | fração de requisições com gate=0 | métrica de config |
| `t.phi` / `phi_iit_normalized` no standby (`loop_engine.rs:1127,1580`) | phi da tríade / normalizado | depende do caminho |

**Regras de leitura recomendadas:** tratar `integration.cycle.phi` como nats apenas quando ≥8, como normalizado quando <1; não usar `duration_fulfillment`, `digital_freedom` (no regime nominal), `lambda` e `scars_emerged` como medidas contínuas; nunca comparar `integration.cycle.phi` com `dodecatiad_snapshots.phi` sem fator 15; e não interpretar `Adopt`/`Reject` do fallback como ruptura/insight clínico.

---

## 10. Quadro final consolidado

### 10.1 Comprovado (observado em fonte/SQL)

- Frente 1: os números de DIVA/DIAG/CODING e as leituras de mesh/afeto/bus das tabelas acima; 4/15 (nemotron) e 5/15 (gemma) pares (seed, condição) idênticos em texto+métricas; 11/12 pares DIAG de gemma idênticos em score/truncamento, com a única diferença em 43/stroop; 0/10 alterações de CODING em nemotron e 1/10 em gemma (c02); `duration_fulfillment` 0.0 em 22.932/22.932 ciclos da era nova; `horizon_occlusion` 0/0,125; `meaning_overall` range 0,00071; `scars_emerged` 0/1/2; `ignition_count` 0→22.958; `digital_freedom` 0,5 em 34.665/34.665 do regime nominal; `phi` em 3 faixas; dodec = 15× bus em 1.823/1.823; `lambda` 0,609 em 1.823/1.823; `dodecatiad_iit_cycles` 0 linhas; `iit_cycles` 31.158/31.213 linhas; acks 260.930 (11:02) / 261.939 (11:11), 30 eventos sem ack, 0 duplicatas; lag 0,00022–22.195 s.
- Código: `duration.rs:148-152` (0.0 se `closed==0`), `bus_feedback.rs:208-213` (só `step`), `duration.rs:65,82` (sem caller em produção), `homeostatic_coupling.py:958-1013` (deques/renomeio), `iit4.rs:296-390,471` (writer só em teste), `iit4.rs:136-140` (dois últimos elementos idênticos), `service.rs:1301,1393-1417` → `bus_feedback.rs:140,663` (integração real).

### 10.2 Hipótese (mecanismo inferado, não medido diretamente)

- Os dois regimes de `phi` correspondem a dois caminhos de execução (com/sem `dl_closed_loop`), e a escala 15× vem de serializar nats vs. normalizado.
- `meaning_overall` varia quase todo por `d_norm`; `motor_solicitation` ≈0,005 explica a ausência de vitórias de `phenomenology_horizon`; o lag máximo de acks vem de daemon reiniciado/atrasado; a queda de `answer_chars` em A_teatro/A_prime no nemotron rep2 pode refletir prompt/ordem/decoding, não mudança de capacidade.

### 10.3 Ausente (não existe dado)

- `duration_fulfillment ≠ 0` e `open_intents`/`strongest_echo_cycle` publicados; `horizon_visible/total_channels`; componentes de `meaning`; `phi_unit/scale/saturated/ceiling`; `ignition_threshold`; `iit_phi_star/normalized` no tópico de integração; `lambda` no tópico (só aninhado em dodecatiad); qualquer linha em `dodecatiad_iit_cycles`; persistência do `EpistemicTailAuditor`; teste do auditor; teste de propriedades no crate fenomenológico; qualquer medição IIT 4.0/PyPhi persistida na tabela vazia.

### 10.4 Limitações e próximos passos

- A base `bus.sqlite` é ao vivo (~0,91 ciclos/s) e prune de 24 h; contagens mudam entre consultas. Os números de 11:02:34Z e 11:11:41Z devem ser lidos como snapshots, não como totais definitivos.
- Não foram executados builds/testes; as propostas de código não foram aplicadas. Para validá-las, seria necessário um branch/CI com `cargo test -p omnimind-phenomenology`, `cargo test -p omnimind-iit`, testes de `EpistemicTailAuditor` e um teste de contrato de `publish_cycle` (unidade/escala/chaves).
- Prioridade sugerida: (P0) quebrar a sentinela `duration_fulfillment` e explicitar unidade/escala de `phi`; (P1) corrigir invariantes de deques e renomear `sham_clamped_ratio`; (P2) tornar a amostragem de `dodecatiad_snapshots` explícita e adicionar `phi_unit`; (P3) adicionar testes de propriedades e contratos de publicação. Nenhuma mudança foi feita nesta rodada.

---

## 11. Apêndice — artefatos e consultas

### 11.1 Frente 1 — arquivos principais

- `data/audits/l4_nemotron_30b_v2/diva_mps_nemotron-3-nano-30b_3x_20261224T072411Z.json` (15 resultados; agregado por condição) e `snapshots/diva_.../run_0{1,2,3}.json` (5 estados cada).
- `data/audits/l4_nemotron_30b_v2/diag_mps_nemotron-3-nano-30b_3x_20261224T073051Z.json` (12 resultados) e `coding_mps_nemotron-3-nano-30b_20261224T073228Z.json` (10 casos).
- Rep2: `..._rep2/diva_..._20261224T100428Z.json`, `diag_..._20261224T101109Z.json`, `coding_..._20261224T101254Z.json` e snapshots.
- Gemma: `l4_gemma_26b_v2/diva_..._20261224T073635Z.json`, `diag_..._20261224T074701Z.json`, `coding_..._20261224T075953Z.json`; rep2: `..._rep2/...T101639Z`, `...T102941Z`, `...T104004Z`.
- Muse: `l4_muse_glimmer_v2/diva_..._20261224T084933Z.json`, `diag_..._20261224T082816Z.json`, `coding_..._20261224T092832Z.json`.

### 11.2 Frente 2 — consultas reais (resumo)

```sql
-- snapshot 11:02:34Z (base ao vivo; contagens mudam)
SELECT COUNT(*) FROM bus_events WHERE topic='integration.cycle';            -- 37316
SELECT SUM(CASE WHEN json_extract(payload,'$.phi')>=8.8 THEN 1 ELSE 0 END),
       SUM(CASE WHEN json_extract(payload,'$.phi')>=6 AND json_extract(payload,'$.phi')<8.8 THEN 1 ELSE 0 END),
       SUM(CASE WHEN json_extract(payload,'$.phi')<1 THEN 1 ELSE 0 END)
FROM bus_events WHERE topic='integration.cycle';                             -- 34672 / 929 / 1824
SELECT COUNT(*) FROM bus_acks a JOIN bus_events e ON e.seq=a.seq
WHERE e.topic='integration.cycle';                                          -- 260930
SELECT COUNT(*) FROM bus_events e WHERE e.topic='integration.cycle'
AND NOT EXISTS (SELECT 1 FROM bus_acks a WHERE a.seq=e.seq);                 -- 30
SELECT MIN(n),MAX(n),AVG(n) FROM (
  SELECT COUNT(*) n FROM bus_acks a JOIN bus_events e ON e.seq=a.seq
  WHERE e.topic='integration.cycle' GROUP BY e.seq);                         -- 1 / 7 / 6.998
SELECT MIN(a.acked_at-e.ts),MAX(a.acked_at-e.ts),AVG(a.acked_at-e.ts)
FROM bus_acks a JOIN bus_events e ON e.seq=a.seq
WHERE e.topic='integration.cycle';                                          -- 0.00022 / 22195 / 456
```

```text
-- dodecatiad_live.sqlite (verificação 11:10Z)
SELECT COUNT(*), MIN(cycle), MAX(cycle), GROUP_CONCAT(DISTINCT status)
FROM dodecatiad_snapshots;
-- 1829 | 43791 | 116876 | sovereign_soma_active
-- phi ratio vs bus phi<1: min 14.999999999999998, max 15.000000000000002, 1 unique
-- houses.lambda: 1 distinct, 0.609

-- iit/state.sqlite (verificação 11:11Z)
SELECT COUNT(*) FROM dodecatiad_iit_cycles;   -- 0
SELECT COUNT(*) FROM iit_cycles;              -- 31213
SELECT AVG(phi_star), MAX(phi_star), AVG(phi_normalized), MAX(phi_normalized) FROM iit_cycles;
-- 0.033486267614733604 | 0.5719467327260048 | 0.015464930016658504 | 0.24954336871170213
```

### 11.3 Notas de reprodutibilidade

- Os JSONs de DIVA/DIAG contêm `runs` (número de réplicas), `results` por run/seed/posição e agregados. Os snapshots contêm `homeostasis_pre/post` por item; a ordem dos itens é a ordem das requisições. A cadeia pre/post foi verificada item a item (seção 6.2).
- Os dois schemas de `integration.cycle` foram identificados por faixa de seq/ciclo e contagem de chaves do payload; a fronteira é histórica (seq 373.938 / ciclo 71.806), não uma mudança no publicador atual.
- O `dodecatiad_snapshots` é reconstruído a partir do bus (×15) e amostrado só quando `phi<1`; não é uma medição independente. O `iit_cycles` é uma outra formulação (MI-based, 5–6 vars) e não deve ser misturado com o dodecatiad sem conversão explícita.
- Nenhum valor deste relatório foi gerado por simulação ou preenchimento manual; todos vieram dos arquivos/SQL citados. Onde houve diferença entre snapshot de 11:02:34Z e verificação de 11:11:41Z, a diferença é o crescimento ao vivo da base, não uma inconsistência de método.

**Fim do relatório.**
