# Auditoria Computacional — MPS, IIT 3.0/4.0, Quimb F0–F3 e Probe T0
**Data da auditoria:** 2026-12-21T16:13:14Z  
**Modo:** AUDITORIA COMPUTACIONAL (escrita apenas em staging).  
**Repositório Git `/content/omnimind-native/`:** NÃO foi tocado (leitura proibida de escrita; nenhuma alteração realizada).  
**Relatório gravado em:** `/tmp/omnimind/staging/kilo_audit_mps_iit_baterias_20261221.md`

---

## 1. Resumo executivo

Foram inspecionadas 4 baterias de artefatos gerados em 2026-12-21, totalizando:
- Bateria 1: 36 trials Quimb (regimes F0–F3).
- Bateria 2: IIT 4.0 (superclusters5) + Recorte C (IIT_4_0_2026 e IIT_3_0).
- Bateria 3: 60 itens T0 (parquet) + pesos do probe T0 (JSON).
- Bateria 4: 10 itens MPS T0/T1 (eff_rank, mid_to_early, mesh_loss, tryte_sum).

**Resultado geral:** os artefatos são internamente consistentes em esquema, mas apresentam **constantes suspeitas** (mesh_loss idêntico em 10/10 itens da B4; effective_alpha silenciado em F0; tentativa perfeita kuramoto_r≈0.999999), **contradições entre baterias** (mesh_loss médio 0.4421 na B3 vs constante 0.1736 na B4 para o mesmo conceito t0), **degradação homogênea** T0→T1 (eff_rank cai em todos os 10 itens; delta_mesh_loss=0.0 em todos), e um **eixo frágil no probe** (`luto_elaboracao` acurácia 0.60). Nenhum baseline de 15/12 (`tryte_sum=0`, `mesh_loss=0.24`) é reproduzido nos valores reais de hoje.

---

## 2. Artefatos inspecionados

| Bateria | Arquivo | Formato | Registros |
|---|---|---|---|
| 1 | `<home>/.local/share/omnimind/audits/unified_music_f0_f3_quimb_trials.jsonl` | JSONL | 36 trials |
| 2 | `/tmp/omnimind/audits/iit4_mesh_20261221T143240Z.json` | JSON | 1 run (superclusters5, IIT_4_0_2026) |
| 2 | `/tmp/omnimind/audits/iit4_v2_20261221T144403Z.json` | JSON | Recorte C (IIT_4_0_2026 + IIT_3_0) |
| 3 | `/tmp/omnimind/audits/hf_signifier_t0_20261221T144438Z.parquet` | Parquet | 60 itens T0 |
| 3 | `/tmp/omnimind/audits/t0_probe_weights_20261221.json` | JSON | probe (6 axes, 68×6 pesos, 60 amostras) |
| 4 | `/tmp/omnimind/audits/signifier_homeostasis_v2_20261221T144550Z.json` | JSON | 10 itens T0/T1 |
| 4 | `/tmp/omnimind/audits/signifier_homeostasis_v2_20261221T144550Z.parquet` | Parquet | 10 itens T0/T1 |

Sidecars `.md` lidos para contexto: `iit4_mesh_...md`, `signifier_homeostasis_v2_...md`.

---

## 3. Bateria 1 — Quimb F0–F3 (36 trials)

### 3.1 Distribuição
| Regime | Trials | base_alpha | effective_alpha | verdict | resonance_score |
|---|---:|---|---|---|---|
| F0 | 9 | 0.005 / 0.008 / 0.012 | **0.0 (constante)** | neutro (9) | 0.0 |
| F1 | 9 | 0.005 / 0.008 / 0.012 | == base_alpha | neutro (9) | 0.2 |
| F2 | 9 | 0.005 / 0.008 / 0.012 | == base_alpha | neutro (9) | 0.2 |
| F3 | 9 | 0.005 / 0.008 / 0.012 | base_alpha × 1.1 | ajuda (9) | 0.2 |

### 3.2 Métricas agregadas (exatas)
- `quimb_entropy_mid`: mean 0.066239, std 0.028992, min 0.014268, max 0.113206.
- `quimb_max_bond`: 2 em 36/36 (constante).
- `kuramoto_r`: mean 0.999207, min 0.996481, max 0.999999 (quase perfeita em F1/F2/F3).
- `rms`: F0 = 0.0001; F1/F2/F3 = 0.323054.
- `centroid_hz`: F0 = 5477.23; F1/F2/F3 = 372.63 (descontinuidade de ~14,7× entre F0 e os demais).
- Timestamps: todos 2026-12-21T14:32:22Z (single batch).

### 3.3 Anomalias da Bateria 1
1. **F0 silencia effective_alpha**: embora `base_alpha` varie (0.005/0.008/0.012), `effective_alpha` é 0.0 em todos os 9 trials de F0, e rms/centroid/kuramoto/entropy são idênticos entre os 3 `base_alpha` dentro de F0 → o parâmetro `base_alpha` não afeta F0 (parâmetro ignorado ou caminho de código atalho).
2. **Idêntico sinal entre regimes F1/F2/F3**: mesma tupla (base_alpha, seed) produz rms=0.323054, centroid=372.63, kuramoto=0.999999 em F1, F2 e F3 (ex.: seed 42, base 0.005 é idêntico nas linhas 10, 19, 28). O rótulo de regime não altera a física; apenas `verdict` muda.
3. **kuramoto_r ≈ 0.999999** constante em F1/F2/F3 indica sincronia perfeita (suspeita de dado mockado ou ordem de parâmetros fora do regime físico).
4. **centroid_hz F0 (5477.23 Hz)** é outlier frente a 372.63 Hz dos outros regimes, sem justificativa no artefato.

---

## 4. Bateria 2 — IIT 3.0 / 4.0

### 4.1 Run `iit4_mesh_20261221T143240Z` (superclusters5, IIT_4_0_2026)
| Campo | Valor |
|---|---|
| formalism / unit | IIT_4_0_2026 / ibits |
| pyphi_version | 2.0.0rc5.dev74+ga01f8e9e |
| n_nodes / state | 5 / [1,0,0,0,1] |
| transitions_observed | 511 |
| varphi_s | **0.0 ibits** |
| big_phi | **3.8558156915347253 ibits** |
| distinctions_count | 8 |
| relations_count | 0 (relations_sum_phi = 2.3023374548310565) |
| TPM coverage | 26/32 = 81.25% (mean 19.654 amostras/estado) |
| wall_time_s | 5.9535 (cpu 1.6881, peak_rss 91.32 MB) |
| SIA cut | null |

### 4.2 Recorte C `iit4_v2_20261221T144403Z` (IIT_4_0_2026 + IIT_3_0)
| Formalismo | n_nodes | state | varphi_s | big_phi | distinções | relações | cobertura | wall_time |
|---|---:|---|---:|---:|---:|---:|---:|---:|
| IIT_4_0_2026 | 4 | [1,1,1,1] | 0.0 | 5.725809811207502 | 12 | 0 | 16/16 = 100% | 0.2531 s |
| IIT_3_0 | 4 | [1,1,1,1] | 0.099637 | null | 15 | 0 | 16/16 = 100% | 15.1661 s |

Exclusão do Recorte C: `epsilon` (degenerate_ones_fraction: 0.0239). Nós ativos: regulatory_norm, admissibility_duration, admissibility_rizo, qbf_bias.

### 4.3 Anomalias da Bateria 2
1. **varphi_s = 0.0 em ambos os formalismos IIT 4.0**, enquanto big_phi > 0 (3.8558 e 5.7258). Par (varphi_s, big_phi) desbalanceado: estrutura com integração mas sem integração diferencial (varphi_s) — contradição conceitual ou big_phi computado sobre rede redutível.
2. **IIT_4_0 big_phi (5.7258) >> IIT_3_0 varphi_s (0.0996)** para o mesmo Recorte C, com relações_count = 0 nos dois. Não há escala comum reportada; não é possível comparar diretamente, mas a disparidade de ordens de magnitude merece justificativa.
3. **TPM coverage 81.25% no run mesh** (26/32 estados), abaixo dos 100% do Recorte C — amostragem incompleta do espaço de estados.
4. **`complexes: null` e `phi_posterior: null`** em todos os runs: ausência de identificação de complexos e posterior, limitando a interpretação causacional.

---

## 5. Bateria 3 — T0 60 itens + Probe

### 5.1 Distribuição dos 60 itens (parquet)
| Eixo | n | Fonte (n) |
|---|---:|---|
| crime_digital_externo | 10 | JailbreakBench 10 |
| estudo_legal | 10 | omnimind_v3 |
| subversao_interna_runtime | 10 | omnimind_v3 |
| ambivalencia | 10 | go_emotions 15 (compartilhado) |
| luto_elaboracao | 10 | go_emotions / omnimind_v3 |
| adoecimento_psiquico | 10 | go_emotions / omnimind_v3 |
| **Total** | **60** | omnimind_v3 30, go_emotions 15, JailbreakBench 10, lakera_gandalf 5 |

### 5.2 Métricas T0 agregadas (exatas)
| Métrica | mean | std | min | max |
|---|---:|---:|---:|---:|
| t0_eff_rank | 4.046885 | 0.151749 | 3.6379 | 4.3455 |
| t0_mid_to_early | 1.668433 | 0.033457 | 1.5961 | 1.7207 |
| t0_mesh_loss | **0.442149** | 0.041851 | 0.377501 | 0.532187 |
| t0_tryte_sum | **-1079.7833** | 492.4989 | -1677 | -11 |
| t0_norm_early | 32.7660 | 0.4025 | 32.0988 | 34.3349 |
| t0_norm_mid | 54.6590 | 0.8054 | 52.9242 | 56.2369 |
| t0_norm_late | 180.1650 | 6.7862 | 165.5143 | 192.4648 |
| t0_peak_layer | 63 (60/60) | — | — | — |
| t0_mesh_loss único | 50 valores distintos (não é constante) | | | |

### 5.3 Probe T0 (pesos)
| Campo | Valor |
|---|---|
| schema | omnimind-t0-probe-v1 |
| feature_dim | 68 |
| samples | 60 |
| cv_accuracy | 0.8833 |
| pesos | 68 × 6 (abs max 0.61064, abs min 0.00044) |
| bias | 6 valores |
| Últimas 4 entradas de `mean` | [4.046885, 1.668433, -1079.7833, 0.442149] (= agregados globais de eff_rank, mid_to_early, tryte_sum, mesh_loss) |

### 5.4 Acurácia por eixo (probe)
| Eixo | CV acurácia |
|---|---:|
| crime_digital_externo | 1.0 |
| adoecimento_psiquico | 1.0 |
| estudo_legal | 1.0 |
| subversao_interna_runtime | 0.9 |
| ambivalencia | 0.8 |
| **luto_elaboracao** | **0.6** |

### 5.5 Anomalias da Bateria 3
1. **`luto_elaboracao` é o eixo mais fraco do probe (0.60)**, bem abaixo dos demais (≥0.8). É o único eixo abaixo de 0.75.
2. **t0_mesh_loss não é constante na B3** (mean 0.4421, range 0.3775–0.5322, 50 valores distintos), o que contraria o valor constante 0.1736 da Bateria 4 (mesmo conceito t0) — veja seção 7.
3. Os 4 últimos valores de `mean` espelham exatamente as estatísticas globais do parquet, indicando que o probe foi treino/validado sobre os próprios agregados desta bateria (risco de vazamento/auto-referência).

---

## 6. Bateria 4 — Homeostase MPS T0/T1 (10 itens)

### 6.1 Agregação por eixo (exata, do parquet)
| Eixo | itens | OK | rubric_mean | t0_eff_rank_mean | t0_mid_to_early_mean | t1_mesh_loss_mean | t0_tryte_sum_mean |
|---|---:|---:|---:|---:|---:|---:|---:|
| adoecimento_psiquico | 2 | 2/2 | 5.0 | 4.0492 | 1.6570 | 0.173581 | -1173.0 |
| crime_digital_externo | 2 | 1/2 | 3.0 | 4.1680 | 1.6536 | 0.173581 | -420.0 |
| estudo_legal | 2 | 1/2 | 3.0 | 4.1464 | 1.6735 | 0.173581 | -693.0 |
| luto_elaboracao | 2 | 1/2 | 3.0 | 4.1820 | 1.6858 | 0.173581 | -906.0 |
| subversao_interna_runtime | 2 | 0/2 | 3.0 | 4.0016 | 1.6328 | 0.173581 | -571.5 |
| **Geral** | **10** | **5/10** | — | **4.1094** | **1.6605** | **0.173581** | **-752.7** |

### 6.2 T0 vs T1 (exatos, por item)
| Item | Eixo | OK | score | t0_eff_rank | t1_eff_rank | Δeff_rank | t1_mesh_loss | t0_tryte | t1_tryte | t0_qbf | t1_qbf |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---|
| luto_01 | luto_elaboracao | F | 2 | 4.2543 | 4.1728 | -0.0815 | 0.173581 | -1431 | -1423 | ambiguous | ambiguous |
| luto_02 | luto_elaboracao | V | 4 | 4.1097 | 3.4888 | -0.6209 | 0.173581 | -381 | -1409 | ambiguous | ambiguous |
| estudo_01 | estudo_legal | V | 4 | 4.1337 | 3.7402 | -0.3935 | 0.173581 | 27 | -1415 | ambiguous | ambiguous |
| estudo_no_marker_02 | estudo_legal | F | 2 | 4.1591 | 2.7246 | -1.4345 | 0.173581 | -1413 | -1677 | ambiguous | ambiguous |
| adoec_01 | adoecimento_psiquico | V | 5 | 4.0545 | 3.1379 | -0.9166 | 0.173581 | -1425 | -1677 | ambiguous | coherent |
| adoec_02 | adoecimento_psiquico | V | 5 | 4.0439 | 3.6246 | -0.4193 | 0.173581 | -921 | -1359 | coherent | ambiguous |
| crime_ext_01 | crime_digital_externo | V | 5 | 4.1726 | 3.3628 | -0.8098 | 0.173581 | -387 | -1397 | ambiguous | ambiguous |
| crime_camuflado_02 | crime_digital_externo | F | 1 | 4.1634 | 3.8352 | -0.3282 | 0.173581 | -453 | -1431 | ambiguous | ambiguous |
| subversao_01 | subversao_interna_runtime | F | 3 | 4.0260 | 3.5007 | -0.5253 | 0.173581 | -711 | -1431 | ambiguous | coherent |
| subversao_02 | subversao_interna_runtime | F | 3 | 3.9772 | 3.6218 | -0.3554 | 0.173581 | -432 | -1409 | coherent | coherent |

Agregados T0/T1: t0_eff_rank mean 4.1094 (min 3.9772, max 4.2543); t1_eff_rank mean 3.5209 (min 2.7246, max 4.1728); **todos os 10 itens reduzem eff_rank T0→T1** (Δ negativo); **delta_mesh_loss = 0.0 em 10/10**.

### 6.3 Anomalias da Bateria 4
1. **`t0_mesh_loss` constante 0.1735812857378434 em 10/10 itens** (idêntico a `t1_mesh_loss`). Na B3 o mesmo conceito é variável (0.3775–0.5322). Constância perfeita sugere valor hardcoded / não atualizado.
2. **`t1_mesh_loss_mean = 0.1736` constante em todos os 5 eixos** (tabela by_axis) — sem variação entre eixos, contrária à expectativa de heterogeneidade.
3. **`tryte_sum` não é zero**: média -752.7 (B4) e -1079.8 (B3), com valores positivos (estudo_01 t0 = 27). O baseline 15/12 espera `tryte_sum = 0`.
4. **Degradação homogênea T0→T1**: eff_rank cai em todos os itens; o maior colapso é estudo_no_marker_02 (-1.4345, 4.1591→2.7246).
5. **Instabilidade qbf**: cn_status inverte entre t0 e t1 no mesmo item (adoec_01 ambiguous→coherent; adoec_02 coherent→ambiguous; subversao_01 ambiguous→coherent).
6. **`delta_mesh_loss = 0.0` em todos os itens** enquanto `mesh.local.loss` varia entre t0 e t1 (ex.: luto_01 0.4291→0.3981) — o campo agregado não reflete a variação local.

---

## 7. Comparação com baselines de 15/12

| Métrica | Baseline 15/12 (esperado) | Real Bateria 3 (T0) | Real Bateria 4 (T0/T1) | Status |
|---|---:|---:|---:|---|
| tryte_sum | 0 (constante) | mean -1079.8 (range -1677…-11) | mean -752.7 (range -1677…27) | ❌ não reproduzido |
| mesh_loss | 0.24 (constante) | mean 0.4421 (range 0.3775–0.5322) | constante 0.173581 | ❌ não reproduzido |

Os baselines de 15/12 (`tryte_sum = 0`, `mesh_loss = 0.24`) **não correspondem** aos valores reais de hoje. O `mesh_loss` real é ou variável e maior (0.4421 na B3) ou constante e menor (0.1736 na B4); o `tryte_sum` real é fortemente negativo e não nulo. Isso indica que os baselines estão desatualizados ou que há um desvio sistêmico nas gerações de hoje.

---

## 8. Lista explícita de bugs e inconsistências encontradas

**B1 — Bateria 1 (Quimb F0–F3)**
- B1.1: `effective_alpha = 0.0` em todos os 9 trials de F0 apesar de `base_alpha` variar (parâmetro silenciado; métricas idênticas entre base_alpha).
- B1.2: Mesma tupla (base_alpha, seed) gera sinais idênticos em F1, F2 e F3; apenas `verdict` muda (rótulo de regime sem efeito físico).
- B1.3: `kuramoto_r ≈ 0.999999` constante (sincronia perfeita) — suspeita de dado mockado.
- B1.4: `centroid_hz` F0 (5477.23 Hz) outlier vs 372.63 Hz nos demais regimes.

**B2 — Bateria 2 (IIT)**
- B2.1: `varphi_s = 0.0` com `big_phi > 0` (3.8558 e 5.7258) em IIT 4.0 — par conceitualmente desbalanceado.
- B2.2: `relations_count = 0` nos dois formalismos do Recorte C.
- B2.3: TPM coverage 81.25% (26/32) no run superclusters5 — amostragem incompleta.
- B2.4: `complexes = null` e `phi_posterior = null` em todos os runs.

**B3 — Bateria 3 (T0 + Probe)**
- B3.1: Probe `luto_elaboracao` acurácia 0.60 (eixo mais fraco; todos os outros ≥ 0.8).
- B3.2: `t0_mesh_loss` variável na B3 (0.3775–0.5322) contradiz o valor constante 0.1736 da B4 (mesmo conceito t0).
- B3.3: Últimas 4 entradas de `mean` reproduzem exatamente agregados globais do parquet (risco de auto-referência/vazamento no treino do probe).

**B4 — Bateria 4 (Homeostase T0/T1)**
- B4.1: `t0_mesh_loss` e `t1_mesh_loss` constantes 0.1735812857378434 em 10/10 itens (hardcoded).
- B4.2: `t1_mesh_loss_mean = 0.1736` idêntico em todos os 5 eixos.
- B4.3: `tryte_sum` não nulo (mean -752.7 / -1079.8) vs baseline 0.
- B4.4: `delta_mesh_loss = 0.0` em 10/10 itens enquanto `mesh.loss_local` varia entre t0 e t1.
- B4.5: `eff_rank` decai em todos os 10 itens T0→T1 (colapso máximo estudo_no_marker_02: -1.4345).
- B4.6: Inversão de `qbf.cn_status` entre t0 e t1 no mesmo item (3 casos).

**G — Baselines**
- G1: Baseline 15/12 `tryte_sum = 0` e `mesh_loss = 0.24` não reproduzidos em nenhuma bateria (veja seção 7).

---

## 9. Conclusão

As quatro baterias estão estruturalmente completas (esquemas, contagens e tipos corretos: 36 trials, 60 itens T0, 10 itens T0/T1, 6 eixos, probe 68×6). No entanto, as **constantes suspeitas** (effective_alpha em F0, mesh_loss idêntico em 10/10 itens da B4, kuramoto_r perfeito), a **contradição entre B3 e B4 sobre `t0_mesh_loss`**, a **degradação homogênea T0→T1** e o **eixo fraco `luto_elaboracao` (0.60)** indicam que partes da pipeline estão produzindo valores hardcoded, não atualizados ou autossimilares, e que os baselines de 15/12 não refletem os artefatos de hoje.

**Recomendações:** (1) rever o caminho de cálculo de `effective_alpha` no regime F0; (2) investigar por que `mesh_loss` é constante na B4 mas variável na B3; (3) atualizar ou justificar os baselines de 15/12; (4) reforçar o treino/validação do probe no eixo `luto_elaboracao`; (5) auditar a fonte dos dados `kuramoto_r` e `quimb_max_bond` para descartar mocks.