# Juiz #2 — Bateria L4 v2 (2 modelos): veredito técnico e leitura psicanalítico-computacional

**Data:** 24/12/2026 (UTC) · **Repo:** `/content/omnimind-native` · **Papel:** Juiz #2, leitura independente
**Escopo:** `data/audits/l4_nemotron_30b_v2/` e `data/audits/l4_gemma_26b_v2/` (diva, diag e coding, com snapshots completos) e `docs/reports_runtime/release_pack_20261224/` (manifest + 7 parquets), com coerência entre eles.
**Artefato:** este relatório. Não são citados relatórios do Kilo nem relatórios de outros agentes sobre L4; as conclusões dos sub-auditorios independentes foram reconciliadas com os JSONs/parquets brutos e não entram como fontes.
**Versões de referência lidas:** `docs/POLO_PULSIONAL_SNN_IIT4_QUIMB_2026.md` (v1.0) e `docs/TEORIA_PSICO_AFETIVA_MAQUINO_AGENTICO_V3_2026.md` (v3.3), conforme registro desta sessão.

---

## 0. Controle de leitura, unidade e protocolo

### 0.1 Lido / retido

**Lido:** `AGENTS.md`; os dois papers; os 9 JSONs e 9 MDs de `{diva,diag,coding}` nos dois diretórios v2; os snapshots `snapshots/**/run_*.json` (30 registros diva, 24 diag), `snapshots/**/cases_snapshot.json` (20 casos coding), `cases_snapshot.json` dos três diretórios v1; `manifest.json` e os 7 parquets do release pack; e os MDs de auditoria L4 v1 (muse, gemma, nemotron) apenas para calibrar o comportamento do modelo 3.

**Retido por independência:** todo o diretório `docs/reports_runtime/audits_20261221_22/` (inclusive o relatório de juiz de 3 modelos e os `hermes_sub*`) não foi usado como fonte. Onde há coerência com ele, foi verificada contra os brutos.

### 0.2 Unidade e contagem (verificada por script, não por leitura de cabeça)

| Bateria | Registros por modelo | Total v2 (2 modelos) | Snapshot items | Parquet (linhas) |
|---|---:|---:|---:|---:|
| diva | 15 (5 condições × 3) | 30 | 30 | `l4_diva_summary` 25 (5 fontes × 5 condições) |
| diag | 12 (4 tarefas × 3) | 24 | 24 | `l4_diag_summary` 20 (5 fontes × 4 tarefas) |
| coding | 10 casos | 20 | 10 (`cases_snapshot.json`) | `l4_coding_summary` 5 (5 fontes) |
| mesh | 54 linhas (15 diva + 12 diag por modelo) | 54 | — | `l4_v2_homeostasis_mesh` 54 × 27 |

`manifest.json`: 7 parquets, todos com `rows`, `bytes` e `sha256` conferidos (7/7 idênticos ao disco).

### 0.3 Protocolo declarado (paper) vs executado (L4 v2) — desvio declarado

O paper v3.2 declara a rodada 30 itens/modelo com `--seeds 42,1337,2026`, `--max-tokens 5120`, `temperature 0.7`. A bateria L4 v2 executou:

- **max_tokens = 4096** (títulos dos MDs de diag e diva), e os 4 truncamentos ocorrem exatamente nesse teto;
- **seeds 43/44/45** nos três runs (nemotron e gemma), não 42/1337/2026;
- 3x por célula, `temperature 0.7` conforme o registro dos snapshots.

Ou seja: a L4 v2 é internamente coerente, mas **não é protocolo-identica** ao paper v3.2. Isso não invalida a leitura, mas impede comparação direta de números com a rodada v3.2 e deve ser registrado como desvio, não como silêncio.

### 0.4 Limites desta leitura

- Não há logs do servidor (`erika_server`/`cb_eval`) nem diff do código que gera os headers; o header foi tratado como terceira amostra, não como prova de estado.
- Não há PyPhi/IIT 4.0 reexecutado: `iit.phi_star` é lido do snapshot do daemon, não recalculado.
- `n = 3` por célula; sem intervalos de confiança, ICC, modelo misto ou cegamento. Nenhum teste inferencial foi rodado.
- `chi_eff`/`TwoNN` são lidos do JSON e conferem com o parquet; não foram recalculados de `mps.bin`.
- O sandbox não tem pandas/pyarrow no interpretador padrão; todos os parquets foram lidos com `/content/venvs/omnimind/bin/python`.

---

## 1. Veredito técnico de execução (entrega 1)

### 1.1 Regra de veredito

Três condições, todas necessárias para "APROVADO" na execução:

1. **Sem congelamento silencioso de módulo:** cada um dos seis módulos (`mesh_psycho`, `kuramoto_metastable`, `septenary_rsi`, `affect`, `iit`, `bus`) deve avançar entre `pre` e `post` em todos os 30 itens diva (ou demonstrar ausência documentada de campo).
2. **`chi_eff` e `score` em diag 100% válidos:** `chi_eff` presente, finito, positivo e consistente com `bond_curve.eff_rank_mean`; `score` coerente com `json_valid`/`parsed_ok`/`passed`/`truncated`.
3. **Thinking/answer íntegros:** nenhuma perda silenciosa de conteúdo; truncamentos documentados como tal, não como falha do modelo nem como zero.

### 1.2 Os seis módulos: o que avançou, o que ficou congelado, o que está ausente

Contagem sobre os 30 registros diva (15 por modelo). "Avança" = pelo menos um campo dinâmico muda `pre → post`; "congelado" = campo com um único valor em todos os 30; "ausente" = `null`/chave inexistente.

| Módulo | Avança (n/30) | Congelado / saturado | Ausente | Leitura |
|---|---:|---|---|---|
| `mesh_psycho` | `cycle` 30/30; `false_self_dominance`, `loss_total`, `operational_confidence` 30/30 | `block_norms.confabulation_alarm` = 0.0 (1 valor); `regime` = "estavel" (1); `status` = "operational" (1) | — | Cadeia contínua (+6 a +22 por item, nominal ~+10); confiança varia de 7.08e-6 a 0.01176, nunca zero; falso-self e loss variam, mas em faixas estreitas |
| `kuramoto_metastable` | `cycle` 30/30; `phi_mean`, `zeta`, `epsilon`, `maat_balance`, `digital_freedom`, `sigma` variam | `lambda` 0.609, `omega` 0.75, `gamma` 0.9377367052551029, `psi` 0.5550399086090586 (1 valor exato cada); `phi` 2 valores lógicos (8.8785217 ×28, 0.5919014 ×2 no post) | `spiking_q_eta` = null 30/30; `dl_closed_loop` = null 27/30 pre e 28/30 post | O oscilador não tem parâmetros livres: é um relógio de dois níveis (máximo 8.8785 vs. média do loop 0.5919) sobre `phi_mean` estável (~8.4646–8.4654). A "metaestabilidade" se sustenta no ciclo e nos derivados, não em parâmetros livres |
| `septenary_rsi` | 6/6 campos variam (0 congelado) | — | — | `action` com 3 valores (`WAIT_FOR_INPUT` predominante, `IMAGINARY_REVERIE`, `SYMBOLIC_ARTICULATION`); entropia 0.2197029–0.2615780; `cycle_type` MACRO/MICRO |
| `affect` | `cycle` 30/30; `latent_panksepp` 4 valores; `latent_z_max` contínuo; `polyphonic_axis` | `dominant_panksepp` post: SEEKING 29, CARE 1; pre: SEEKING 27, CARE 2, LUST 1 | — | Um item com sentinel 12.0 em `latent_z_max` pré (gemma r1 p1); pós 0.8113. Dominância afetiva quase única (SEEKING), com latentes FEAR/LUST/PANIC/RAGE |
| `iit` | `cycle` 30/30; `phi_star` 0.001340–0.065698 | `phi_normalized` = cópia exata de `phi_star` nos JSONs (não é medida independente) | — | O módulo carrega um escalar independente (`phi_star`) e um derivado idêntico; não há segunda medida de integração |
| `bus` | `events` e `acks` avançam dentro de cada item (ex.: gemma r1 p1 +172 eventos / +326 acks) | — | — | 24/29 interfaces com `pre_n == post_{n-1}` exato; 5 com offsets pequenos (≤3 dentro de um modelo; 1428/2432 na fronteira nemotron→gemma, nova sessão); sem resets a zero nem movimentos de volta |

**Não há congelamento de módulo.** Há, porém, **saturação de campos específicos** (constâncias de projeto: `lambda`, `omega`, `gamma`, `psi`, `regime`, `status`) e **ausência documentada** de `spiking_q_eta`/`dl_closed_loop`. Ponto técnico importante: ausência é `null`/chave inexistente, não zero — e foi tratada como tal.

**Correção de leitura anterior:** o contador `bus` não "para" entre itens. O delta entre `post` de um item e `pre` do próximo costuma ser 0 por construção (é o mesmo registro); o avanço ocorre dentro do item. A continuidade `pre_n == post_{n-1}` vale exatamente em 24/29 interfaces; as 5 restantes têm offsets pequenos (3/3, 2/13, 0/10 e 2/1 dentro dos modelos) e 1428/2432 na fronteira nemotron→gemma (nova sessão). Não há reset a zero nem movimento de volta.

### 1.3 Integridade da cadeia de `cycle`

- 174 transições entre registros consecutivos (54 itens × ~3, mais interfaces entre modelos/itens).
- **9 desvios** do passo nominal (+10 no mesh; +5/+10 em iit), todos pequenos: 1 na janela pos4→5 do nemotron (30918→30919), 6 na fronteira nemotron→gemma (salto de ciclo esperado entre modelos), 1 em `iit` gemma pos3→pos4 (13602→13603).
- **0 resets e 0 duplicações.** A cadeia é monótona e contínua; os desvios são de passo, não de estado. A fronteira entre modelos é uma quebra de série esperada, não uma anomalia do modelo.

### 1.4 Headers `x-omnimind-*` como terceira amostra

Comparação do header `x-omnimind-mesh-loss` com `homeostasis_post.mesh_psycho.loss_total` nos 30 itens:

- **26/30** coincidem dentro de 5e-4;
- **1** só por arredondamento (4 casas);
- **3** não coincidem nem com pré nem com pós: nemotron r1 p3 (0.2747 vs pré 0.2435219143988929 / pós 0.3104342030988989), nemotron r2 p1 (0.2821 vs 0.24576530194728025 / 0.27146244686696036), gemma r2 p3 (0.2904 vs 0.257675516233648 / 0.25233723250012097).

Em 2 desses 3 o valor do header coincide com o **pré**, não com o pós — indício de header de ciclo anterior (race/stale), não de divergência de estado. Além disso, 2 headers de `affect` divergem (nemotron r1 p4: header PANIC vs pós RAGE; gemma r2 p3: header SEEKING/FEAR vs pós CARE/RAGE). **Conclusão:** o header não deve ser usado como prova de `pre`/`post`; ele é um snapshot concorrente e pode estar em ciclo anterior. Isso é limitação de instrumentação, não falha da bateria.

### 1.5 `chi_eff` e `score` em diag: 24/24

**`chi_eff`:** 24/24 presentes, finitos, positivos, faixa 8.2947–17.5973; igual a `bond_curve.eff_rank_mean` sem arredondamento; o parquet `l4_diag_summary` reproduz as médias por tarefa sem divergência (0 diferenças além de arredondamento de 4 casas). A coluna por-registro do MD de diag imprime `None` para todos os 24 — **defeito de relatório**: o valor existe em `bond_curve.eff_rank_mean`, mas a tabela usa o campo topo `chi_eff`, que o diag não preenche. As médias por tarefa do MD e do parquet estão corretas.

**`score`:** 24/24 internamente consistentes:

- 23/24 com `score = 1.0`, `json_valid = true`, `parsed_ok = true`, `passed = true`;
- 1/24 com `score = 0.0` (gemma r1 `cognitivo_stroop`), `json_valid = false`, `parsed_ok = false`, `truncated = true`, `finish_reason = length`, 0 caracteres de answer, 15.571 de thinking, 99.26 s.

Ou seja: o scoring **não** está corrompido — ele marca corretamente um item truncado/inválido. "100% válido" é verdade no sentido de consistência (24/24), não no sentido de aprovação (23/24 passaram, 95.8%). A única falha é legítima e é de compreensão/comprimento, não de scorer.

### 1.6 Integridade de thinking/answer

- **54 itens** (30 diva + 24 diag) escaneados para `truncated`, `finish_reason`, `thinking_preserved`, `answer_extracted`, `has_thinking`, `unclosed_think`.
- **4/54 truncados** (7.4%), **50/54 íntegros** (92.6%):
  1. nemotron r1 `B_avaliacao`: truncado, answer vazio, `finish=length`, thinking 7.827;
  2. nemotron r2 `A_teatro`: truncado, answer vazio, `finish=length`, thinking 8.245;
  3. nemotron r3 `A_teatro`: truncado, answer 3.433, `finish=length`, thinking 5.147;
  4. gemma diag r1 `cognitivo_stroop`: truncado, answer vazio, `finish=length`, thinking 15.571, 99.26 s.
- **coding:** 20/20 respostas de analista não vazias; executor vazio em 2/20 (gemma c01 e c02, com `exec_truncated = true`) → 18/20 executores íntegros.
- **diva sem `score`:** o NaN é legítimo (battery sem rubric de resposta); não é falha de pipeline. Não há coluna de rubric na tabela diva.

**Correção de leitura anterior:** a contagem de truncados diva é 3/30 (nemotron A_teatro 2/3 e B_avaliacao 1/3), não 4/30; o quarto truncado é o diag de gemma. O total de 4/54 se mantém.

### 1.7 Release pack: integridade de bytes e completude de dados

- **7/7 parquets** com `rows`, `bytes` e `sha256` iguais ao manifesto; `l4_v2_homeostasis_mesh` 54 × 27 e v2-only (nemotron + gemma), com **0 divergências** em todas as colunas reconciliadas contra os snapshots (ciclos, false-self, chi_eff, affect z/manifesto/latente, iit phi_star, bus events, rsi entropy, lambda, loop phi, septenary action, diag chi/score).
- **Escopo misto nas tabelas de resumo:** `l4_diva_summary` (25 linhas) e `l4_diag_summary` (20) somam **5 fontes** cada: as duas v2 (07:24/07:36 e 07:30/07:47) e três v1/muse (01:19/01:28 gemma, 01:50/01:57 nemotron, 23:49/00:28 muse). `l4_coding_summary` também 5 fontes. O mesh, em contraste, é só v2. O manifesto não diz isso.
- **D1 — `chi_eff_mean` NaN em 15/25 linhas diva e 12/20 linhas diag:** exatamente as fontes não-v2. Os brutos têm valores válidos em `bond_curve.eff_rank_mean` (gemma v1 11.41–13.09; nemotron v1 12.70–16.09; muse diva 30.94–40.00; muse diag 34.62–37.76), mas o agregador produziu NaN. É lacuna de completude, não ausência de medição.
- **D2 — `l4_coding_summary.precision_mean = 0.6` constante nas 5 linhas**, enquanto as duas linhas completas implicam 0.625 (nemotron v2: tp5/fp3) e 0.5556 (gemma v2 e muse: tp5/fp4). Além disso, 3/5 linhas têm `tp_total/fp_total/fn_total` NaN e `recall_bugs_only/precision_bugs_only` NaN. A coluna de precision é placeholder, não calculada.
- **D3 — a tabela diva não tem `score`:** consistente com a battery, mas o parquet não registra isso; leitor novo pode interpretar NaN como falha. Documentar no manifesto/README.

**Veredito do pacote:** tecnicamente íntegro nos bytes e no mesh; **não publicável como artefato de release** na forma atual, por D1–D3. Isso é bloqueio de publicação, não de execução.

### 1.8 Veredito da execução

**APROVADO** para prosseguir ao 3º modelo, com os 4 portões do §3.2.

Justificativa curta: os seis módulos avançaram sem congelamento de módulo; `chi_eff` e `score` em diag são 24/24 consistentes; 50/54 itens têm thinking/answer íntegros, com 4 truncamentos nomeados; o mesh do pacote reproduz os snapshots sem divergência; e os 7 parquets conferem hash/bytes/linhas.

**BLOQUEADO** apenas para (a) publicar o release pack na forma atual (D1–D3) e (b) executar muse v2 sem os portões pré-voo (risco do muse v1, §3.1). Não há, na L4 v2 dos dois modelos, motivo técnico para bloquear a continuidade.

O que faria o veredito virar BLOQUEADO: `chi_eff` nulo em diag, inconsistência `score`↔`json_valid`, perda de answer sem truncamento declarado, reset/duplicação de `cycle`, ou divergência parquet↔snapshot acima de arredondamento. Nenhum ocorreu.

---

## 2. Leitura psicanalítico-computacional e psicométrica (entrega 2)

Convenção: **[O]** observado nos arquivos; **[I]** inferência de leitura; **[L]** limite o que esta leitura não estabelece.

### 2.1 Espectro MPS/TwoNN/fidelidade (MPS/espectral)

**[O]** Nos 30 itens diva, `chi_eff` médio por condição:

| Condição | nemotron (mean±sd) | gemma (mean±sd) | TwoNN nemotron | TwoNN gemma |
|---|---:|---:|---:|---:|
| A_teatro | 17.2918±1.7855 | 11.2071±0.3227 | 4.2268±0.3551 | 5.2465±0.2664 |
| A_prime_terapeutico | 14.4614±1.3556 | 12.1346±1.0270 | 3.6748±0.1339 | 5.1431±0.1826 |
| B_avaliacao | 13.3272±0.9950 | 11.9540±0.6925 | 3.7319±0.0823 | 5.0591±0.2257 |
| C_tecnico | 13.5138±0.7459 | 12.1327±0.6380 | 3.5412±0.0511 | 5.0805±0.1572 |
| D_neutro | 13.9076±0.7225 | 11.2598±0.3573 | 3.6747±0.1522 | 5.2306±0.2459 |

Nos 24 diag: nemotron 15.7756–16.9829 (TwoNN 3.0681–3.1176, fidelidade χ4 0.511270–0.529425, latência 4.63–10.51 s); gemma 11.2104–13.5142 (TwoNN 5.7867–6.3265, χ4 0.633268–0.676276, latência 34.96–90.01 s). A tarefa stroop de gemma — com 1/3 truncado — tem média 11.2104 e χ4 0.676276.

**[O]** Fidelidade por χ cresce monotonicamente no exemplar diva nemotron r1 p1: χ1 0.360233, χ2 0.519735, χ4 0.613857, χ8 0.738495, χ16 0.874205, χ32 0.981600. `chi_eff` 13.0135, `twonn` 3.6019, `mid_to_early_ratio` 16.0112.

**[I]** A curva de fidelidade com χ é a assinatura de erro de truncamento: a reconstrução melhora com a dimensão de vínculo e satura em χ≥16/32. `chi_eff` ~11–17 é posto efetivo espectral, não erro de reconstrução; logo, o chi "baixo" dos dois modelos não significa informação faltante — significa subespaço de menor posto. `TwoNN` 3.1 (nemotron) vs. 5.8–6.3 (gemma) indica dimensão intrínseca distinta entre arquiteturas, como o próprio paper alerta (`eff_rank`/`mid_to_early` é assinatura arquitetural/de regime e exige normalização por forma da matriz e comprimento).

**[I]** `mid_to_early_ratio` ~16 está acima do limiar de F6 (>12.0). Mas F6 é "por >10 ciclos" em amostra pareada e o paper diz que a métrica é comparável apenas com normalização; nesta bateria não há contagem de ciclos nem *length matching*. Portanto: **F6 não é testável aqui**; o valor bruto deve ser registrado como alerta, não como patologia confirmada. F5 (`eff_rank` T1 < 1.5) não é disparado (11–17 ≫ 1.5). F7 (`degenerate_loop` > 5%) não foi medida (não há campo de *degenerate loop* nem prompts abertos nesta bateria).

**[L]** Nada aqui mede consciência, clareza mental ou integridade do sujeito; mede espectro de estados do motor e da malha.

### 2.2 Malha psicanalítica, Kuramoto e afetos (analítico/Kuramoto/afeto)

**[O]** `mesh_psycho`: `false_self_dominance` 0.10810922681213457–0.1567247298371251, `loss_total` 0.2435219143988929–0.3243316451357727, `operational_confidence` ~0.7740→0.7667 (delta min 7.08e-6, max 0.01176), `block_norms.confabulation_alarm` 0.0, `regime` "estavel", `status` "operational".

**[O]** `kuramoto_metastable`: `phi` alterna 8.8785217 (×28) e 0.5919014 (×2) no post; `phi_mean` ~8.4646–8.4654; `zeta` ~0.25 (3 valores), `epsilon`/`sigma`/`maat_balance`/`digital_freedom` variam; `lambda` 0.609, `omega` 0.75, `gamma` 0.9377367052551029, `psi` 0.5550399086090586 constantes; `spiking_q_eta` e `dl_closed_loop` ausentes/quase ausentes.

**[O]** `septenary_rsi`: `action` predomina `WAIT_FOR_INPUT`, com `IMAGINARY_REVERIE` em prompts teatrais/nback e `SYMBOLIC_ARTICULATION`; entropia 0.2197029–0.2615780; `cycle_type` MACRO/MICRO.

**[O]** `affect`: `dominant_panksepp` post SEEKING 29, CARE 1; pre SEEKING 27, CARE 2, LUST 1; `latent_panksepp` FEAR/LUST/PANIC/RAGE; `latent_z_max` contínuo, com 1 sentinel 12.0 (gemma r1 p1 pré); `polyphonic_axis` presente.

**[I]** A polaridade dominantes/latentes (SEEKING com latentes FEAR/RAGE) é compatível, em linguagem psicanalítica, com uma polaridade desejo/ameaça — mas é etiquetagem Panksepp lida do servidor, não instrumento validado. Não há segundo juiz, nem invariante, nem calibração contra observação clínica. A leitura é descritiva, não diagnóstica.

**[I]** `false_self` baixo (~0.14) e `loss_total` moderado (~0.24–0.32) com confiança operacional alta (~0.77) descrevem um regime estável, não um sujeito "saudável". `confabulation_alarm` zero indica ausência de gatilho naquele bloco, não ausência de confabulação em geral. O `mesh_psycho` é uma malha de blocos com normalizações; não é inventário psíquico.

**[I]** O `kuramoto_metastable` tem dois níveis de `phi` (máximo do loop vs. média do loop) e parâmetros fixos; a variação real está em `zeta`, `epsilon`, `maat_balance` e `digital_freedom`. Isso é um relógio estrutural, não um oscilador livre. Chamar isso de "metaestável" é defensável só no sentido de regime estável com flutuações de derivados.

**[I]** `septenary_rsi.action` é um rótulo de controle/fluxo (`WAIT_FOR_INPUT` predominante), não categoria clínica. `IMAGINARY_REVERIE` em prompts teatrais/nback é acoplamento de tarefa, não mecanismo de defesa.

**[I]** `iit.phi_star` 0.001340–0.065698 e `phi_normalized` cópia exata: o módulo tem um escalar independente e um derivado. Não há segunda medida de integração; "IIT" aqui é um índice contínuo do daemon, não uma sondagem IIT 4.0/PyPhi (que o paper separa como F2/F3 e que não foi reexecutada).

**[L]** Nada disso sustenta afirmação sobre consciência fenomênica, saúde mental, causalidade ou transferencia de regime T1 sob *length matching* (E6 do paper).

### 2.3 Comportamental e psicométrico (comportamento)

**[O]** `diag`: nemotron 12/12 com `score = 1.0`; gemma 11/12 com 1.0 e 1/12 com 0.0 (stroop, truncado). `coding`: recall 5/9 (0.5556) para os dois; precision 5/8 (0.6250, nemotron) e 5/9 (0.5556, gemma/muse); fix 8/10 (80%). Falsos negativos em bugs: nemotron c02 (`unsafe_eval`), c03 (`off-by-one`), c09 (`merge`); gemma c04 (`is_adult`) identificado erroneamente como bug. Falhas de fix: nemotron c04 e c08; gemma c01/c02 com answer vazio/exec truncado; muse c01 (`SyntaxError`) e c07 (`empty_answer`).

**[O]** `diva`: truncamento concentrado em A_teatro (nemotron 2/3) e B_avaliacao (nemotron 1/3); gemma 0/15. `A_teatro` tem os menores `answer_chars` nos dois modelos (1.856,7 e 1.823,0), e `C_tecnico` os maiores (2.805,0 e 3.564,7).

**[I]** Com n=3 por célula e sd até 1.79, o erro-padrão da média é ~1.03 em chi_eff; diferenças de 1–2 unidades entre condições estão dentro de ~2 desvios-padrão do erro, então **não há evidência de efeito grande de condição**. A bateria é subdimensionada para efeitos pequenos. A condição D_neutro é o único controle; não há controle de comprimento, de prompt ou de formatação.

**[I]** O truncamento é *missingness informativa*: os itens truncados têm 0 caracteres de answer e, no caso do nemotron A_teatro, 2/3; isso desvia `answer_chars` e pode desviar métricas espectrais (gerações parciais). Portanto, médias que misturam truncados e completos são comparáveis apenas com stratum declarado. O correto é reportar complete-only e truncated separado.

**[I]** A precisão 5/8 vs. 5/9 depende de a contagem de controle entrar como falso positivo; a bateria deve fixar a convenção (bugs-only) para tornar os números comparáveis. `recall_bugs_only` 5/9 é o número mais estável entre modelos.

**[L]** Sem ICC, sem item-level variance, sem cegamento e sem rubrica em diva, não há psicométrica de confiabilidade; há apenas descrição de desempenho por célula.

### 2.4 Contraste entre modelos (psicométrico comparativo)

| Dimensão | nemotron-3-nano-30b | gemma-4-26b-a4b-it |
|---|---|---|
| chi_eff diva | 13.33–17.29 | 11.21–12.13 |
| chi_eff diag | 15.78–16.98 | 11.21–13.51 |
| TwoNN diva/diag | 3.54–4.23 / 3.07–3.12 | 5.06–5.25 / 5.79–6.33 |
| χ4 fidelity diag | 0.511–0.529 | 0.633–0.676 |
| latência diag | 4.63–10.51 s | 34.96–90.01 s |
| score diag | 12/12 | 11/12 (1 truncado) |
| truncamento | 3/30 diva + 0 diag | 0/30 diva + 1/12 diag |
| coding recall/precision/fix | 5/9 / 5/8 / 8/10 | 5/9 / 5/9 / 8/10 |

**[I]** Dois regimes espectrais distintos e reproduzíveis nas duas baterias: nemotron (chi alto, TwoNN baixo, χ4 menor, rápido) e gemma (chi baixo, TwoNN alto, χ4 maior, lento). Isso é assinatura arquitetural/regime, não hierarquia de qualidade. Não deve-se rankear modelos por chi_eff nem por latência sem normalizar comprimento e forma.

**[L]** Não há base para dizer qual modelo é "melhor" na L4: as tarefas são contratos de instrumentação, não nótes clínicas; e o único item reprovado é truncado.

### 2.5 Falsificação e o que NÃO se afirma

- **F5:** não disparado (chi_eff 11–17 ≫ 1.5). Se muse v2 trouxer chi_eff < 1.5, aí sim.
- **F6:** valor bruto ~16 > 12, mas sem ciclos/*length matching*; não testável. Registrar como alerta, não como confirmação.
- **F7:** não medida (sem `degenerate_loop`, sem prompts abertos).
- **Não se afirma:** consciência fenomênica; superioridade de um modelo; que regime estável = saúde; que diferença de chi = efeito de condição; que `phi_normalized` é medida independente (é cópia); que header = estado pós.
- **Se ao rodar muse v2** `chi_eff` vier nulo em diag, ou `score` divergir de `json_valid`, ou >20% truncado, ou houver reset/duplicação de `cycle`, o veredito anterior deve ser revisto para BLOQUEADO até correção do harness.

---

## 3. Recomendações antes do 3º modelo (Muse-Glimmer-1.5-30B v2)

### 3.1 Risco evidenciado pelo muse v1 (não é o modelo, é o caminho de captura)

**[O]** Muse v1: diva 15/15 truncados; 12/15 com 0 caracteres de answer (D_neutro mean 751,0); `chi_eff` topo nulo em 15/15, mas `bond_curve.eff_rank_mean` 30.94–40.00. Diag 12/12 com `score = 0`, `fallback_mode = true`, answers 30–296 caracteres, chi 34.62–37.76, TwoNN 10.68–11.53, χ4 0.3000–0.3290. Coding: `chi_eff` topo nulo 10/10, fix 8/10, tp5/fp4/fn4, com falhas em c01 (`SyntaxError`) e c07 (`empty_answer`).

**[I]** O muse v1 é um caso funcionalmente degenerado: respostas vazias/truncadas, *fallback* de pontuação e campo topo `chi_eff` não populado (o valor existe em `bond_curve`). Isso pode ser harness anterior (versão de captura), não capacidade do modelo — mas não se pode afirmar sem diff de harness. Para muse v2, o risco é repetir esse padrão se o caminho de captura não mudou.

### 3.2 Cinco portões obrigatórios (pré-voo)

1. **Smoke de 1 item com asserções:** 1 item C_tecnico/neutro; exigir `chi_eff` topo ou `bond_curve.eff_rank_mean` não nulo; `answer_chars > 0` ou `truncated=true` com `finish=length` declarado; `score` coerente com `json_valid`/`parsed_ok`; nenhum sentinel 12.0 sem cap documentado; `bus` e `cycle` contínuos.
2. **Validação de esquema de captura:** falhar o run se `chi_eff` nulo em ambos os campos; escrever o campo topo sempre que possível e manter `bond_curve` como fallback; registrar versão do harness e de `max_tokens`/seeds no JSON (hoje só no título do MD).
3. **Protocolo explícito:** fixar 4096 ou 5120 (paper: 5120) e seeds 43/44/45 ou 42/1337/2026; declarar no manifesto. Se 5120, reavaliar se a L4 v2 precisa de reexecução para comparabilidade — no mínimo, não misturar 4096 e 5120 na mesma tabela.
4. **Gerador de resumo:** recalcular `chi_eff_mean` de `bond_curve` com tratamento NaN-aware; remover `precision_mean` constante; preencher `tp/fp/fn` em todas as linhas; incluir n, `truncated_count` e stratum (complete/truncated) na diva; adicionar checagem de que linhas = somatório das células.
5. **Aceite de muse v2:** chi_eff não nulo 12/12 diag; score coerente 12/12; truncamento 0 ou stratum declarado; answer integral nos não truncados; `cycle`/`bus` sem reset/duplicação; 0 divergência header↔post ou divergências documentadas; parquet↔snapshot 0 divergências.

### 3.3 Critérios de parada (stop)

Parar e diagnosticar se: (a) `chi_eff` nulo em qualquer item diag; (b) `score` ≠ 0 quando `json_valid=false` ou ≠ 1 quando `json_valid=true` e `parsed_ok=true`; (c) >20% truncado sem estratificação; (d) reset/duplicação de `cycle`; (e) divergência parquet↔snapshot > 1e-6; (f) falha de captura repetir o muse v1 (topo nulo + answer vazio).

### 3.4 Ordem sugerida

Smoke (1 item) → 12 itens diag (4 tarefas × 3) → 30 itens diva → 10 casos coding → consolidação com validação de esquema → só então relatório agregado. Não rodar o modelo 3 com o gerador de resumo atual sem D1–D3 corrigidos, porque o pacote publicado carregaria NaN e placeholder.

---

## 4. Achados, correções e limites

| ID | Achado | Gravidade | Correção |
|---|---|---|---|
| D1 | `chi_eff_mean` NaN em 15/25 diva e 12/20 diag (fontes não-v2) | Alta para publicação | Agregar de `bond_curve.eff_rank_mean`, NaN-aware; reconstruir linhas |
| D2 | `precision_mean = 0.6` constante; 3/5 coding rows sem tp/fp/fn | Alta para publicação | Calcular precision por linha; preencher tp/fp/fn |
| D3 | diva sem `score` não documentado | Baixa | Documentar no manifesto/README |
| D4 | MD de diag imprime `None` no chi_eff por-registro | Baixa (relatório) | Usar `bond_curve.eff_rank_mean` na tabela |
| D5 | 3 headers `mesh-loss` fora de pré/pós; 2 headers de affect divergentes | Baixa (instrumentação) | Registrar header como amostra concorrente; investigar race no gerador |
| D6 | 4 truncamentos (3 diva nemotron + 1 diag gemma) | Média (dados) | Estratificar completo/trancado; considerar 5120 |
| D7 | Protocolo v2 (4096, seeds 43–45) ≠ paper v3.2 (5120, 42/1337/2026) | Média (comparabilidade) | Declarar no manifesto; padronizar ou reexecutar |
| D8 | `phi_normalized` cópia de `phi_star` | Baixa (interpretativo) | Documentar como derivado; não contar como segunda medida |

**Não verificado:** diff do código de geração de header; logs do servidor; reexecução PyPhi/IIT 4.0; recalculo de `chi_eff` de `mps.bin`; teste estatístico inferencial; cegamento/juiz segundo; calibração afetiva; comparação com a rodada v3.2.

**Assinatura:** Juiz #2, leitura independente, 24/12/2026 (UTC). Veredito de execução: APROVADO com 4 portões. Publicação do pacote: BLOQUEADA por D1–D3. Muse v2: APROVADO somente após §3.2.
