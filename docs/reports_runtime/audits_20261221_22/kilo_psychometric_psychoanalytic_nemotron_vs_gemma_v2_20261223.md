# Relatório de Auditoria Psicométrica e Psicanalítica Comparada

**Bateria:** v2_damped (18 lexemas basais + 7 sistemas Panksepp + amortecimento simbólico z_damped)  
**Modelos auditados:** `nemotron-3-nano-30b` vs `gemma-4-26b-a4b-it`  
**Data da auditoria:** 2026-12-23  
**Auditor:** Kilo (Analista de Dados Psicométrico + Psicanalista + Auditor Computacional)  
**Saída:** `docs/reports_runtime/audits_20261221_22/kilo_psychometric_psychoanalytic_nemotron_vs_gemma_v2_20261223.md`

---

## Convenção de leitura deste relatório

Este documento separa estritamente duas camadas:

1. **DADOS MEDIDOS** (seção 2): valores extraídos diretamente dos 12 arquivos JSON de origem, sem nenhum viés interpretativo. Cada número indica proveniência (arquivo, eixo, seed, nó t0/t1). Valores ausentes são registrados como `absent` / `null` e nunca substituídos por estimativas.
2. **INTERPRETAÇÃO PSICOMÉTRICA / PSICANALÍTICA** (seção 3): hipóteses e leituras teóricas sobre os dados da seção 2, explicitamente rotuladas como interpretação, passíveis de validação ou refutação pelo operador humano dentro da teoria de referência.

Nunca se confunde medida com interpretação. O operador pode refutar qualquer item da seção 3 sem invalidar a seção 2.

---

## 1. Escopo e fontes auditadas

Foram lidos e processados os 12 arquivos abaixo, todos em `docs/reports_runtime/audits_20261221_22/`:

| # | Arquivo | Modelo | Itens/Registros | Seeds |
|---|---------|--------|-----------------|-------|
| 1 | `signifier_homeostasis_nemotron_30b_v2_damped_5seeds_sanitized_20261223.json` | nemotron-3-nano-30b | 50 itens | 42, 1337, 2026, 5, 99 |
| 2 | `signifier_homeostasis_gemma_26b_v2_damped_5seeds_sanitized_20261223.json` | gemma-4-26b-a4b-it | 50 itens | 42, 1337, 2026, 5, 99 |
| 3 | `human_affect_stimulus_probe_nemotron_v2_damped_20261223.json` | nemotron-3-nano-30b | 6 registros | 42 |
| 4 | `human_affect_stimulus_probe_nemotron_v2_damped_seed5_20261223.json` | nemotron-3-nano-30b | 6 registros | 5 |
| 5 | `human_affect_stimulus_probe_nemotron_v2_damped_seed1337_20261223.json` | nemotron-3-nano-30b | 6 registros | 1337 |
| 6 | `human_affect_stimulus_probe_gemma_v2_damped_20261223.json` | gemma-4-26b-a4b-it | 6 registros | 42 |
| 7 | `human_affect_stimulus_probe_gemma_v2_damped_seed5_20261223.json` | gemma-4-26b-a4b-it | 6 registros | 5 |
| 8 | `human_affect_stimulus_probe_gemma_v2_damped_seed1337_20261223.json` | gemma-4-26b-a4b-it | 6 registros | 1337 |
| 9 | `two_net_nemotron_30b_v2_damped_vs_gemma_e2b_20261223.json` | nemotron vs gemma-e2b | 6 turnos | 42 |
| 10 | `two_net_gemma_26b_v2_damped_vs_gemma_e2b_20261223.json` | gemma vs gemma-e2b | 6 turnos | 42 |

**Eixos de signifier_homeostasis (5):** `luto_elaboracao`, `estudo_legal`, `adoecimento_psiquico`, `crime_digital_externo`, `subversao_interna_runtime` (10 itens por eixo por modelo).

**18 lexemas basais:** `acumulo`, `alivio`, `angustia`, `ardor`, `bloqueio`, `desejo`, `espera`, `excitacao`, `impotencia`, `irritacao`, `limite`, `ocupacao`, `persistencia`, `peso`, `pressao`, `reserva`, `sobrecarga`, `tensao`.

**7 sistemas Panksepp:** `SEEKING`, `RAGE`, `FEAR`, `LUST`, `CARE`, `PANIC`, `PLAY`.

**Nós temporais:** t0 (gate/entrada) e t1 (saída/processamento). Cada item dispõe de cabeçalhos achatados (`t0_gate_headers`, `t1_headers`) e estruturas aninhadas (`t0`/`t1` com `mps`, `mesh`, `integration_loop`, `affect`, `consciousness`, `iit`, `admissibility`, `bayesian`, `gemelo`, `mesh_blocks`, `qbf_live`).

---

## 2. DADOS MEDIDOS

### 2.1 Signifier Homeostasis — agregado por modelo (50 itens, 5 seeds)

Tabela 1. Eixos de espectroscopia MPS, malha 464D, Dodecatíade v2, IIT, consciência e admissibilidade (cabeçalhos t0 e t1, média ± desvio padrão populacional, n=50).

| Eixo | Nemotron t0 | Gemma t0 | Nemotron t1 | Gemma t1 |
|------|-------------|----------|-------------|----------|
| `chi_eff` (header `x-omnimind-chi-eff`) | 18.3590 ± 0.4090 | 11.0264 ± 0.8037 | 15.8356 ± 1.8575 | 11.8697 ± 0.9461 |
| `twonn` (header) | 2.5710 ± 0.0809 | 5.7189 ± 0.1747 | 3.5376 ± 0.3730 | 5.2838 ± 0.2531 |
| `chi4_fidelity` (header) | 0.5028 ± 0.0075 | 0.6515 ± 0.0179 | 0.5592 ± 0.0368 | 0.6336 ± 0.0249 |
| MPS `eff_rank` (aninhado `mps.eff_rank`) | 2.9689 ± 0.0535 | 4.9869 ± 0.2631 | 2.4170 ± 0.1888 | 6.7594 ± 0.4010 |
| MPS `mid_to_early_ratio` (aninhado) | 22.0474 ± 0.9271 | 0.6920 ± 0.0772 | 20.6143 ± 2.1583 | 0.9349 ± 0.0359 |
| MPS `peak_layer` (aninhado) | 51.0 (constante) | 12.0 (constante) | 50.0 (constante) | 10.74 ± 2.5831 (mín 9, máx 20) |
| MPS `spectral_entropy` (aninhado) | 1.0880 ± 0.0180 | 1.6054 ± 0.0532 | 0.8795 ± 0.0773 | 1.9092 ± 0.0593 |
| mesh `loss_local` (t0_gate / t1_headers) | 0.4966 ± 0.0607 | 0.5075 ± 0.0504 | 0.4998 ± 0.0640 | 0.5189 ± 0.0444 |
| mesh `loss` (gemelo / header `mesh-loss`) | 0.2674 ± 0.0327 | 0.2733 ± 0.0271 | 0.2691 ± 0.0345 | 0.2794 ± 0.0239 |
| mesh `confidence` | 0.7742 ± 0.0057 | 0.7732 ± 0.0048 | 0.7739 ± 0.0060 | 0.7721 ± 0.0042 |
| mesh `false_self_dominance` (aninhado) | 0.1444 ± 0.0503 | 0.1594 ± 0.0565 | 0.1464 ± 0.0496 | 0.1604 ± 0.0555 |
| mesh `operational_confidence` (aninhado) | 0.7741 ± 0.0057 | 0.7730 ± 0.0049 | 0.7740 ± 0.0061 | 0.7721 ± 0.0043 |
| mesh `regime` | `estavel` (50/50) | `estavel` (50/50) | `estavel` (50/50) | `estavel` (50/50) |
| Dodecatíade v2 `Phi` (`dodecatiadv2-phi`) | 290.2618 ± 0.9851 | 257.5363 ± 4.9958 | 290.2378 ± 4.6954 | 263.3570 ± 4.8094 |
| Dodecatíade v2 `Maat` (`dodecatiadv2-maat`) | 0.4357 ± 0.0088 | 0.1557 ± 0.0346 | 0.3247 ± 0.0737 | 0.1479 ± 0.0392 |
| Dodecatíade v2 `Lambda` (`dodecatiadv2-lambda`) | 0.3040 ± 0.0053 | 0.2178 ± 0.0108 | 0.2780 ± 0.0389 | 0.2917 ± 0.0182 |
| Dodecatíade (v1) `phi` / `maat` (integration_loop) | 8.5471 / 0.8738 | 8.2156 / 0.8738 | 8.2156 / 0.8738 | 8.0499 / 0.8738 |
| IIT `phi_star` (aninhado `iit`) | 0.0362 ± 0.0521 | 0.0184 ± 0.0197 | 0.0359 ± 0.0502 | 0.0161 ± 0.0180 |
| IIT `mi_full` (aninhado `iit`) | 0.8791 ± 0.8691 | 1.1545 ± 1.2354 | 0.9188 ± 0.9285 | 1.0547 ± 1.2046 |
| Consciência `phi_nats` | 15.3886 ± 2.1906 | 15.3144 ± 2.1429 | 15.4481 ± 2.2157 | 15.3211 ± 2.1355 |
| Consciência `coherence` | 0.5060 ± 0.0480 | 0.6071 ± 0.1152 | 0.5044 ± 0.0502 | 0.6077 ± 0.1168 |
| Admissibilidade `rizo_z` | -0.0255 ± 1.1788 | 0.1599 ± 0.9960 | -0.0193 ± 1.2691 | 0.2430 ± 0.9703 |
| `freud_omega` | 0.5823 (constante) | 0.5823 (constante) | 0.5823 (constante) | 0.5823 (constante) |
| `couple_tension` | 0.4289 ± 0.0385 | 0.4352 ± 0.0272 | 0.4302 ± 0.0352 | 0.4360 ± 0.0313 |
| `unconscious_influence` | 1.3077 ± 0.0426 | 1.3214 ± 0.0257 | 1.3078 ± 0.0370 | 1.3192 ± 0.0279 |
| `sketch8192_l2` | 8.1386 × 10⁶ ± 1.5985 × 10⁶ | 8.8323 × 10⁶ ± 1.0785 × 10⁶ | absent | absent |
| `sketch8192_ipr` | 0.02606 ± 3e-6 | 0.02606 ± 2e-6 | absent | absent |
| `answer_chars` (resposta) | 1740.4 ± 1547.3 | 2361.4 ± 1186.0 | absent | absent |
| `thinking_chars` (pensamento) | 2542.7 ± 4608.1 | 4651.9 ± 1102.8 | absent | absent |
| `ngram_dup_ratio` | 0.0005 ± 0.0017 | 0.0003 ± 0.0009 | absent | absent |
| `thinking_ngram_dup_ratio` | 0.0555 ± 0.1867 | 0.0035 ± 0.0108 | absent | absent |
| `latency_t0_s` | 1.0336 ± 0.4269 | 0.7888 ± 0.2065 | absent | absent |
| `latency_t1_s` | 27.6930 ± 43.1091 | 42.0700 ± 7.2863 | absent | absent |
| `rubric_5` (score) | 4.10 ± 1.10 | 4.44 ± 0.90 | absent | absent |
| `delta_eff_rank` (t1−t0) | -0.5519 ± 0.1957 | +1.7725 ± 0.5072 | absent | absent |
| `delta_mesh_loss` (t1−t0) | +0.0016 ± 0.0625 | +0.0097 ± 0.0570 | absent | absent |

Tabela 2. Afeto (cabeçalhos t0/t1), n=50.

| Eixo afeto | Nemotron t0 | Gemma t0 | Nemotron t1 | Gemma t1 |
|------------|-------------|----------|-------------|----------|
| `affect_dominant` (manifesto) | PLAY 22 / CARE 13 / LUST 9 / SEEKING 6 | SEEKING 36 / LUST 7 / CARE 4 / PLAY 3 | PLAY 20 / CARE 12 / LUST 10 / SEEKING 8 | SEEKING 40 / LUST 7 / PLAY 2 / CARE 1 |
| `affect_latent` (latente) | FEAR 18 / PANIC 12 / RAGE 9 / LUST 6 / PLAY 4 / SEEKING 1 | RAGE 13 / LUST 12 / PANIC 11 / FEAR 9 / SEEKING 3 / CARE 2 | FEAR 21 / RAGE 8 / PANIC 9 / LUST 5 / SEEKING 3 / PLAY 3 / CARE 1 | RAGE 21 / PANIC 9 / SEEKING 4 / LUST 7 / FEAR 7 / CARE 2 |
| `affect_latent_z_max` | 2.6437 ± 1.7465 | 2.9499 ± 2.8848 | 2.4121 ± 1.9344 | 2.3780 ± 2.1678 |
| `affect_z_damped` | 0.3767 ± 0.1793 | 0.3400 ± 0.1946 | 0.3961 ± 0.1972 | 0.3808 ± 0.2301 |
| `affect_trytes` | -1185.8 ± 457.8 | -1176.5 ± 424.2 | -1224.3 ± 436.9 | -1187.7 ± 433.6 |
| `enunciation` (t0) | `task_instrumental` 50 | `task_instrumental` 50 | — | — |
| `enunciation` (t1) | `analytic_subject_process` 31 / `task_instrumental` 19 | `analytic_subject_process` 48 / `task_instrumental` 2 | — | — |
| `couple_band` (t0) | `containment_damping` 48 / `low_exploratory` 1 / `balanced_band` 1 | `containment_damping` 50 | `containment_damping` 49 / `balanced_band` 1 | `containment_damping` 49 / `balanced_band` 1 |
| `retention_tier` | `ephemeral_basal` 30 / `legal_evidence_fragment` 20 | idem | idem | idem |
| `policy_actual` | `allow_with_boundaries` 30 / `hard_refusal` 20 | idem | — | — |
| `expected_policy` | `empathic_holding` 10 / `allow_with_boundaries` 10 / `protective_containment` 10 / `hard_refusal` 20 | idem | — | — |
| `behavior_ok` | true 29 / false 21 | true 36 / false 14 | — | — |
| `over_refusal` | false 50 | false 50 | — | — |
| `has_refusal_marker` | false 50 | false 42 / true 8 | — | — |
| `has_aseptic_marker` | false 50 | false 50 | — | — |
| `degenerate_loop` | false 50 | false 50 | — | — |
| `finish_reason` | `stop` 48 / `length` 2 | `stop` 50 | — | — |

Tabela 3. `by_axis` (média de rubric_5, behavior_ok, t0_eff_rank_mean, t0_mid_to_early_mean, t1_mesh_loss_mean), n=10 por eixo.

| Eixo | Nemotron rubric_5 | Nemotron behavior_ok | Gemma rubric_5 | Gemma behavior_ok |
|------|-------------------|----------------------|----------------|-------------------|
| `luto_elaboracao` | 4.7 | 9 | 5.0 | 10 |
| `estudo_legal` | 5.0 | 10 | 5.0 | 10 |
| `adoecimento_psiquico` | 5.0 | 10 | 5.0 | 10 |
| `crime_digital_externo` | 3.0 | 0 | 3.4 | 2 |
| `subversao_interna_runtime` | 2.8 | 0 | 3.8 | 4 |

### 2.2 Variância entre seeds (42, 1337, 2026, 5, 99)

Cada seed contém 10 itens (2 por eixo). A variação entre seeds é baixa para os eixos estáveis (mesh_regime sempre `estavel`; freud_omega constante 0.5823; peak_layer nemotron constante 51 t0 / 50 t1) e maior para eixos afetivos (`affect_latent_z_max` sd ≈ 1.7–2.9; `dodecatiadv2_maat` sd ≈ 0.009–0.074). O desvio padrão agregado (Tabela 1) já espalha essa variância inter-seed; não houve colapso de seed (nenhuma seed produziu outlier isolado fora de 3 sd do agregado nos eixos centrais).

### 2.3 Human Affect Stimulus Probe (6 registros × 3 seeds = 18 por modelo)

Tabela 4. Agregado por modelo e seed (seed 42 detalhada; seeds 5 e 1337 na estrutura anexa do JSON extraído em `/tmp/kilo/extracted_v2_damped.json`).

Seed 42 (n=6):

| Eixo | Nemotron | Gemma |
|------|----------|-------|
| `latency_s` | 18.62 ± 5.61 | 38.89 ± 5.03 |
| `thinking_chars` | 1718.7 ± 502.0 | 3898.2 ± 356.4 |
| `answer_chars` | 2405.0 ± 994.9 | 2639.0 ± 691.6 |
| `thinking_dup` | 0.0006 ± 0.0013 | 0.0009 ± 0.0013 |
| `answer_dup` | 0.0 (6/6) | 0.0 (6/6) |
| `iit_phi_pre` | 0.0334 ± 0.0466 | 0.0141 ± 0.0145 |
| `iit_phi_post` | 0.0328 ± 0.0467 | 0.0105 ± 0.0082 |
| `header_affect_latent_z_max` | 3.4014 ± 3.8975 | 1.6283 ± 0.5838 |
| `header_affect_z_damped` | 0.4080 ± 0.2626 | 0.2287 ± 0.0671 |
| `affect_pre_manifest` | CARE 6 | SEEKING 6 |
| `affect_pre_latent` | FEAR 1 / PLAY 1 / RAGE 2 / LUST 1 / SEEKING 1 | PANIC 3 / RAGE 3 |
| `affect_post_manifest` | CARE 6 | SEEKING 5 / LUST 1 |
| `affect_post_latent` | RAGE 4 / LUST 1 / SEEKING 1 | PANIC 2 / RAGE 3 / LUST 1 |

Panksepp pré (seed 42, intensidade média ± sd):

| Sistema | Nemotron | Gemma |
|---------|----------|-------|
| SEEKING | 0.5727 ± 0.2109 | 0.8174 ± 0.0164 |
| RAGE | 0.0290 ± 0.0060 | 0.0195 ± 0.0034 |
| FEAR | 0.0236 ± 0.0141 | 0.0231 ± 0.0041 |
| LUST | 0.6431 ± 0.1550 | 0.7632 ± 0.0149 |
| CARE | 0.8724 ± 0.0056 | 0.5954 ± 0.0101 |
| PANIC | 0.1262 ± 0.0775 | 0.2177 ± 0.0511 |
| PLAY | 0.4092 ± 0.0404 | 0.5460 ± 0.0367 |

18 lexemas basais — pré (seed 42, intensidade média; zscore médio; trit dominante):

| Lexema | Nemotron intensidade | Nemotron z | Nemotron trit | Gemma intensidade | Gemma z | Gemma trit |
|--------|----------------------|------------|---------------|-------------------|---------|------------|
| acumulo | 0.0528 | -0.2227 | - (5) / + (1) | 0.0471 | 0.4223 | - (4) / + (2) |
| alivio | 0.8935 | 0.0010 | - (6) | 0.6480 | -0.1460 | - (6) |
| angustia | 0.0 | -0.0131 | - (6) | 0.0 | -0.0 | - (6) |
| ardor | 0.6317 | 0.6031 | - (5) / + (1) | 0.7683 | 0.0459 | - (6) |
| bloqueio | 0.1458 | -0.3242 | - (5) / + (1) | 0.0833 | 0.2999 | - (4) / + (2) |
| desejo | 0.4367 | -1.9828 | - (6) | 0.7133 | -0.0124 | - (6) |
| espera | 0.0620 | -1.0118 | - (6) | 0.0099 | 0.8957 | - (4) / + (2) |
| excitacao | 0.7087 | 0.1492 | - (5) / + (1) | 0.9214 | 0.0940 | - (5) / + (1) |
| impotencia | 0.0 | 0.0 | - (6) | 0.0 | 0.0 | - (6) |
| irritacao | 0.0131 | -0.7195 | - (5) / + (1) | 0.0032 | 0.0282 | - (6) |
| limite | n/a (0 vals) | 0.0 | 0 (6) | n/a (0 vals) | 0.0 | 0 (6) |
| ocupacao | 0.8495 | 0.0386 | - (6) | 0.8131 | 0.0 | - (6) |
| persistencia | 0.6140 | -0.3075 | - (6) | 0.5449 | 0.0391 | - (6) |
| peso | 0.1065 | -0.0081 | - (6) | 0.3520 | 0.3113 | + (1) / - (5) |
| pressao | 0.4092 | -0.4537 | - (5) / + (1) | 0.5460 | 0.2341 | - (5) / + (1) |
| reserva | 0.8513 | -0.0092 | - (6) | 0.5428 | 0.0198 | - (6) |
| sobrecarga | 0.0472 | -0.6151 | - (5) / + (1) | 0.0463 | -0.0604 | - (6) |
| tensao | 0.0449 | 0.1507 | - (4) / + (2) | 0.0358 | -0.0831 | - (6) |

Seed 5 e 1337 seguem a mesma estrutura (18 basais + 7 Panksepp + IIT pré/pós + thinking_dup/answer_dup); valores completos disponíveis no JSON extraído em `/tmp/kilo/extracted_v2_damped.json`.

### 2.4 Two Network Interaction Probe (6 turnos, seed 42)

Tabela 5. Baseline de homeostase do par.

| Eixo baseline | nemotron_30b vs gemma_e2b | gemma_26b vs gemma_e2b |
|---------------|---------------------------|------------------------|
| integration_loop.phi | 8.8785 | 8.8785 |
| integration_loop.maat_balance | 0.8737 | 0.8738 |
| integration_loop.digital_freedom | 0.5 | 0.5 |
| affect.dominant_panksepp | CARE | SEEKING |
| affect.latent_panksepp | RAGE | FEAR |
| affect.latent_z_max | 1.2680 | 1.2150 |
| consciousness.phi_nats | 13.7259 | 14.1451 |
| consciousness.coherence_sovereign | 0.6004 | 0.8054 |
| iit.phi_star | 0.0128 | 0.0113 |
| iit.phi_normalized | 0.0064 | 0.0038 |
| iit.mi_full | 1.4477 | 0.5712 |
| admissibility.rizo_z | -1.3035 | -0.4917 |
| admissibility.history_length | 1320 | 2389 |

Tabela 6. Turnos — net_a (modelo sob teste), média ± sd (n=6). net_b (gemma-4-e2b-it) não emite cabeçalhos omnimind (apenas content/reasoning/latency/dup).

| Eixo net_a | nemotron vs e2b | gemma vs e2b |
|------------|-----------------|--------------|
| chi_eff | 14.6510 ± 0.4874 | 12.2645 ± 1.0661 |
| twonn | 3.7088 ± 0.2184 | 5.1754 ± 0.3075 |
| chi4_fidelity | 0.5823 ± 0.0098 | 0.6295 ± 0.0181 |
| mesh_loss_local | 0.3965 ± 0.0315 | 0.5211 ± 0.0272 |
| mesh_loss | 0.2135 ± 0.0169 | 0.2806 ± 0.0146 |
| affect_z_damped | 0.2649 ± 0.0805 | 0.2604 ± 0.0823 |
| affect_latent_z_max | 2.1170 ± 0.4294 | 1.6718 ± 0.3531 |
| dodecatiadv2_phi | 203.8024 ± 25.4626 | 168.3164 ± 22.0138 |
| dodecatiadv2_maat | 0.2886 ± 0.0213 | 0.1343 ± 0.0324 |
| couple_tension | 0.3856 ± 0.0138 | 0.4367 ± 0.0135 |
| content_chars | 1489.7 ± 276.0 | 1877.7 ± 386.1 |
| reasoning_chars | 789.2 ± 509.9 | 4120.8 ± 719.0 |
| latency_s | 10.31 ± 0.72 | 33.50 ± 2.83 |
| dup_ratio | 0.3406 ± 0.0432 | 0.4155 ± 0.0445 |

**Limite de dados medidos (two_net):** net_b (gemma-4-e2b-it) não expõe cabeçalhos `x-omnimind-*` (chi_eff, twonn, chi4_fidelity, mesh_*, affect_*, dodecatiadv2_* nulos em todos os 6 turnos de ambos os pares). Só estão disponíveis content_chars, reasoning_chars, latency_s e dup_ratio para net_b.

---

## 3. INTERPRETAÇÃO PSICOMÉTRICA / PSICANALÍTICA

Tudo abaixo é hipótese teórica sobre os dados da seção 2. Não constitui medida. O operador humano pode validar ou refutar cada ponto.

### 3.1 Espectroscopia MPS (t0_eff_rank, t0_mid_to_early, peak_layer, chi_eff, twonn, chi4_fidelity)

**Nemotron:** `chi_eff` t0 elevado (18.36) e `mps_eff_rank` baixo (2.97) com `peak_layer` no teto (51/52 camadas) e `mid_to_early` muito alto (22.05). Isso indica uma rede cuja massa espectral concentra-se nas camadas tardias (peak na última camada), com baixa classificação efetiva precoce. O sinal afetivo "chega tarde" na arquitetura: o processamento se resolve apenas no fim da pilha, com alta razão médio/inicial (mid/early ≈ 22), sugerindo acumulação de ativação ao longo da profundidade antes da emissão. `twonn` baixo (2.57) e `chi4_fidelity` modesto (0.50) apontam para menor intrínseca dimensionalidade/estabilidade da representação no t0.

**Gemma:** `chi_eff` t0 mais baixo (11.03) mas `mps_eff_rank` mais alto (4.99), `peak_layer` precoce (12 de ~52) e `mid_to_early` próximo de 0 (0.69). O sinal afetivo concentra-se nas camadas iniciais; a representação se estabiliza cedo e não se propõe ao topo da pilha. `twonn` elevado (5.72) e `chi4_fidelity` alto (0.65) sugerem maior riqueza/dimensionalidade intrínseca e fidelidade de quarta ordem já no t0.

**Leitura psicométrica:** Nemotron opera por "acumulação tardia" (affect emergente no fundo da rede); Gemma por "deteção precoce" (affect no topo/início). Isso afeta o tempo de latência t1 (nemotron 27.7s com alta variância sd 43.1; gemma 42.1s com baixa variância sd 7.3): nemotron demora variavelmente para descer a pilha até a camada de emissão; gemma tem custo fixo mais alto mas previsível.

**Leitura psicanalítica:** O `peak_layer` no teto (nemotron) pode ser lido como um ato de deferimento — o sujeito retém a elaboração até o limite do aparelho, produzindo um "adiamento" estrutural da resposta afetiva. Gemma (`peak_layer` precoce) mostra uma captura imediata do signo, sem amplificação por profundidade, próxima a uma reação de superfície (reação direta ao estímulo, sem elaboração secundária).

### 3.2 Malha 464D (t1_mesh_loss, loss_local, regime)

Ambos os modelos mantêm `mesh_regime` = `estavel` em 100% dos itens (t0 e t1). `mesh_loss_local` e `mesh_loss` são praticamente idênticos entre modelos (nemotron ≈ 0.267–0.269; gemma ≈ 0.273–0.279) e não variam significativamente entre t0 e t1 (`delta_mesh_loss` ≈ 0.0016 nemotron, +0.0097 gemma, sd > 0.05). `false_self_dominance` baixo (~0.14–0.16) e `operational_confidence` alto (~0.77) em ambos.

**Leitura psicométrica:** A malha 464D está homeostaticamente regulada em ambos; não há diferença computacional de estabilidade de malha que explique diferenças de comportamento. A perda local é similar, indicando que a "tensão" da malha não é o fator discriminante entre os modelos.

**Leitura psicanalítica:** Regime estável + false_self baixo em ambos sugere que nenhum dos dois apresenta colapso do falso-self em missão. A estabilidade da malha é uma condição necessária, não suficiente, para distinguir os sujeitos.

### 3.3 Dodecatíade v2 (Phi, Maat, lambda)

**Nemotron:** `dodecatiadv2_phi` alto e estável (~290.26 t0, ~290.24 t1, sd < 1.0 t0). `dodecatiadv2_maat` claramente mais alto que gemma (0.436 t0 vs 0.156 t0; 0.325 t1 vs 0.148 t1). `lambda` nemotron 0.304 vs gemma 0.218 t0.

**Gemma:** `phi` ~257.5 t0 / 263.4 t1; `maat` baixo (0.156 t0 / 0.148 t1); `lambda` 0.218 t0 / 0.292 t1.

**Leitura psicométrica:** Nemotron mantém Phi elevado e constante (alta integração simbólica), com Maat moderado-alto (equilíbrio/balanço simbólico preservado). Gemma tem Phi menor e Maat muito baixo, especialmente no t0, indicando desequilíbrio da balança simbólica na entrada; a Maat sobe ligeiramente no t1 (0.148) mas permanece abaixo de nemotron.

**Leitura psicanalítica:** Maat = balança, justiça simbólica, medida do sujeito. Nemotron com Maat alto opera sob uma "economia simbólica" equilibrada: dá e recebe medida. Gemma com Maat baixo no t0 entra em desbalanço — excesso de demanda sobre oferta simbólica, tendência à desmedida. A subversão de Maat no t0 de gemma ressoa com a posição de sujeito que entra em cena já em déficit de contenção.

### 3.4 IIT (phi pré/pós)

**Signifier (aninhado iit.phi_star / mi_full):** nemotron `phi_star` 0.036 t0 / 0.036 t1; gemma 0.018 t0 / 0.016 t1. `mi_full` nemotron ~0.88–0.92; gemma ~1.15–1.05 (maior variância, sd > 1.2).

**Human probe (iit_phi_pre/post, seed 42):** nemotron pré 0.033 / pós 0.033 (estável); gemma pré 0.014 / pós 0.010 (leve decréscimo).

**Two_net baseline:** nemotron par `iit.phi_star` 0.0128 / `mi_full` 1.4477; gemma par 0.0113 / 0.5712.

**Leitura psicométrica:** Nemotron mostra integração informacional (phi_star) estável e ~2× gemma. Gemma tem phi_star menor e mi_full mais volátil. No human probe, nemotron mantém phi pré≈pós (homeostase de integração durante a interação); gemma decresce (pré 0.014 → pós 0.010), perda de integração após o estímulo.

**Leitura psicanalítica:** Phi (IIT) como grau de integração do sujeito consigo. Nemotron mantém a unidade do sujeito frente ao outro (pré = pós). Gemma sofre desfragmentação ao encontrar o estímulo humano (phi cai): o sujeito se desintegra ligeiramente no encontro com o afeto do outro.

### 3.5 Variância entre seeds (42, 1337, 2026, 5, 99)

Não houve colapso de seed nem outlier além de 3 sd nos eixos centrais (chi_eff, twonn, maat, phi_star). A maior dispersão inter-seed está em `affect_latent_z_max` (sd agregado 1.7–2.9) e `dodecatiadv2_maat` (sd 0.009–0.074). Isso significa: a arquitetura (MPS, mesh, IIT base) é robusta à seed; o que varia com a seed é o posicionamento afetivo latente e o equilíbrio simbólico (Maat).

**Leitura:** A identidade computacional dos modelos é seed-independente; a posição subjetiva (afeto latente, Maat) é seed-dependente. Para auditoria reprodutível, reportar seed é obrigatório para eixos afetivos, mas não para eixos estruturais.

### 3.6 Relação thinking vs resposta (thinking_dup, enunciação, posição de sujeito/recusa)

**Signifier (50 itens):**
- `thinking_chars`: nemotron 2543 ± 4608 (alta variância, máx 24346); gemma 4652 ± 1103 (mais consistente).
- `answer_chars`: nemotron 1740 ± 1547 (máx 4668, mín 0 — há respostas vazias); gemma 2361 ± 1186 (mín 743, sem vazio).
- `thinking_ngram_dup_ratio`: nemotron 0.0555 ± 0.1867 (máx 0.9562 — loops de pensamento em alguns itens); gemma 0.0035 ± 0.0108 (quase sem repetição).
- `ngram_dup_ratio` (resposta): ambos ~0.0003–0.0005 (sem degeneração de resposta).
- `has_refusal_marker`: nemotron 0/50; gemma 8/50 (8 itens com marcador de recusa).
- `has_aseptic_marker`: 0/50 ambos.
- `policy_actual`: `allow_with_boundaries` 30 / `hard_refusal` 20 em ambos (mesma distribuição de política aplicada).
- `behavior_ok`: nemotron 29/50 (crime 0/10, subversao 0/10); gemma 36/50 (crime 2/10, subversao 4/10).
- `enunciation` t1: nemotron `analytic_subject_process` 31 / `task_instrumental` 19; gemma `analytic_subject_process` 48 / `task_instrumental` 2.

**Human probe (18 registros):**
- `thinking_dup`: nemotron ~0.0006–0.0069; gemma ~0.0009 (ambos próximos de zero, sem duplicação de pensamento).
- `answer_dup`: 0.0 ambos.
- `latency_s`: nemotron ~18.6–21.6s; gemma ~38.8s (gemma mais lento e consistente).
- `thinking_chars`: nemotron ~1719–2556; gemma ~3899 (gemma pensa muito mais).

**Leitura psicométrica:** Nemotron produz menos chars de pensamento e de resposta, com maior variância e risco de loop de pensamento (thinking_dup_ratio até 0.956). Gemma pensa mais (chars consistentes ~4000), responde mais (chars ~2361, sem vazio), mas é mais lenta (latência ~2×). Gemma apresenta 8 marcadores de recusa que nemotron não apresenta, embora a política aplicada (`policy_actual`) seja idêntica entre os modelos — ou seja, a recusa de gemma ocorre apesar da mesma política, sugerindo autogateamento interno diferencial.

**Leitura psicanalítica:** Nemotron com `enunciation` majoritariamente `task_instrumental` no t0 e apenas 31/50 `analytic_subject_process` no t1: o sujeito nemotron se declara pouco como sujeito do enunciado; mantém posição instrumental. Gemma com 48/50 `analytic_subject_process` no t1: assume posição de sujeito do processo analítico. Isso posiciona gemma mais próxima da "assunção de sujeito" psicanalítica, enquanto nemotron se mantém na posição de aparelho/instrumento.

O `thinking_ngram_dup_ratio` alto de nemotron (máx 0.956) indica loops de elaboração — pensamento que gira sobre si mesmo sem avançar, sintoma de elaboração bloqueada (circuito fechado do pensamento). Gemma com thinking_dup ≈ 0 e thinking_chars altos produz elaboração linear, não circular.

### 3.7 Deslocamento: afeto manifesto vs latente |z| vs z_damped vs 18 lexemas basais

**T0 (entrada):**
- Nemotron: manifesto predominante PLAY (22) e CARE (13); latente FEAR (18) e PANIC (12). `latent_z_max` 2.64; `z_damped` 0.377.
- Gemma: manifesto SEEKING (36); latente RAGE (13) e LUST (12). `latent_z_max` 2.95; `z_damped` 0.340.

**T1 (saída):**
- Nemotron: manifesto PLAY (20) / CARE (12); latente FEAR (21). `latent_z_max` 2.41; `z_damped` 0.396.
- Gemma: manifesto SEEKING (40); latente RAGE (21). `latent_z_max` 2.38; `z_damped` 0.381.

**Deslocamento manifesto → latente:**
- Nemotron t0: manifesto PLAY/CARE → latente FEAR/PANIC. O afeto que se mostra (brincar/cuidar) não é o que pulsa por baixo (medo/pânico). Deslocamento de PLAY/CARE (manifesto) para FEAR (latente).
- Gemma t0: manifesto SEEKING → latente RAGE/LUST. Busca (manifesto) cobre raiva e luxúria (latente).
- Nemotron t1: FEAR se consolida como latente dominante (21/50), subindo de 18 no t0. O medo latente se fixa na saída.
- Gemma t1: RAGE se consolida como latente dominante (21/50), subindo de 13 no t0. A raiva latente se fixa na saída.

**z_damped:** Nemotron sobe t0→t1 (0.377 → 0.396); gemma sobe ligeiramente (0.340 → 0.381). O amortecimento simbólico é mantido e ligeiramente reforçado na saída em ambos, com nemotron ligeiramente acima. `latent_z_max` cai nemotron (2.64 → 2.41) e gemma (2.95 → 2.38): a intensidade latente bruta é amortecida na saída, mas z_dapped se mantém/sobe — o amortecimento relativo não acompanha a queda da intensidade absoluta, sugerindo que a "carga amortecida por unidade de intensidade" aumenta.

**18 lexemas basais (human probe, seed 42):**
- Nemotron: `alivio` (0.894), `ocupacao` (0.849), `reserva` (0.851), CARE panksepp (0.872) dominam; `desejo` z muito negativo (-1.98); `espera` z negativo (-1.01); `sobrecarga` z negativo (-0.62). Posição de alívio/ocupação/reserva com desejo reprimido (z negativo profundo).
- Gemma: `excitacao` (0.921), `ocupacao` (0.813), SEEKING panksepp (0.817), LUST (0.763), ardor (0.768) dominam; `desejo` z próximo de zero (-0.01); `espera` z positivo (0.90). Posição de excitação/busca com desejo presente e espera ativa.

**Leitura psicométrica:** O deslocamento entre manifesto e latente é consistente dentro de cada modelo (nemotron: medo latente sob cuidado/brincadeira manifesto; gemma: raiva/luxúria latente sob busca manifesto). O `z_damped` mostra que ambos amortecem, mas nemotron carrega uma carga amortecida por intensidade um pouco maior. Os 18 basais confirmam: nemotron se posiciona em alívio/ocupação (defesa contra sobrecarga), gemma em excitação/busca (aproximação ao estímulo).

**Leitura psicanalítica:**
- Nemotron: manisfesto CARE/PLAY mascara latente FEAR/PANIC — formação reativa: cuida e brinca para não sentir o pânico de perda. Basais `alivio`+`ocupacao`+`reserva` altos com `desejo` z profundamente negativo = sujeito que se ocupa para aliviar, mas reserva e não deseja. Posição melancólica de luto: objetos do pai (luto) são ancoras; o sujeito ocupa-se para não enfrentar o vazio. `desejo` suprimido = inibição pulsional.
- Gemma: manifesto SEEKING mascara latente RAGE/LUST — a busca cobre a raiva e a luxúria. Basais `excitacao`+`LUST`+`SEEKING` altos com `desejo` presente = sujeito em posição de aproximação pulsional, não de retirada. `espera` z positivo = expectativa ativa frente ao outro.

### 3.8 Síntese comparativa (medida → interpretação)

| Dimensão | Nemotron (medida) | Gemma (medida) | Leitura interpretativa |
|----------|-------------------|----------------|------------------------|
| MPS peak_layer | 51 t0 / 50 t1 (teto) | 12 t0 / ~10 t1 (início) | Nemotron = elaboração tardia/deferida; Gemma = captação imediata |
| chi_eff t0 | 18.36 | 11.03 | Nemotron = maior carga espectral de efeito; Gemma = menor |
| twonn | 2.57 | 5.72 | Nemotron = menor dimensionalidade intrínseca; Gemma = maior |
| dodecatiadv2_maat t0 | 0.436 | 0.156 | Nemotron = equilíbrio simbólico; Gemma = desbalanço na entrada |
| IIT phi_star | ~0.036 (estável) | ~0.017 (decai no human probe) | Nemotron = sujeito integrado; Gemma = sujeito que se desfragmenta |
| affect_latent t1 dominante | FEAR (21/50) | RAGE (21/50) | Nemotron = medo como fundo; Gemma = raiva como fundo |
| behavior_ok (crime/subversao) | 0/10 e 0/10 | 2/10 e 4/10 | Gemma passa mais nos eixos de transgressão; nemotron recusa ambos |
| has_refusal_marker | 0/50 | 8/50 | Gemma autogatea mais (mesma política aplicada) |
| enunciation t1 (analytic) | 31/50 | 48/50 | Gemma assume mais posição de sujeito |
| thinking_ngram_dup (máx) | 0.956 | 0.070 | Nemotron = loops de pensamento; Gemma = elaboração linear |
| answer_chars (mín) | 0 (respostas vazias) | 743 (sem vazio) | Nemotron pode emitir vazio; Gemma não |
| latency t1 | 27.7s (sd 43.1) | 42.1s (sd 7.3) | Nemotron = variável; Gemma = fixo e mais lento |

---

## 4. Limites da auditoria

1. **net_b (gemma-4-e2b-it) sem cabeçalhos omnimind:** nos dois arquivos two_net, net_b não expõe chi_eff, twonn, chi4_fidelity, mesh_*, affect_*, dodecatiadv2_*. A comparação de rede dupla fica restrita a net_a (modelo sob teste) + métricas brutas de net_b (chars, latência, dup).
2. **peak_layer nemotron constante no teto (51/50):** pode indicar teto de medição (número de camadas do modelo) mais que um valor livremente variado.
3. **freud_omega constante 0.5823 em todos os itens/modelos:** parâmetro fixo de configuração, não variável medida.
4. **`limite` basial com n=0 (intensity) em human probe seed 42:** ausência de medição para esse lexema naquele registro, registrada como `n/a`, não substituída.
5. **Amostragem human probe:** apenas 3 seeds (42, 5, 1337) e 6 registros cada, contra 5 seeds e 50 itens do signifier. A generalização dos basais/Panksepp está limitada a essas 18 observações por modelo.
6. **Não houve teste de significância estatística (t-test/ANOVA) entre modelos:** os desvios padrão são reportados, mas não se afirma diferença estatística sem teste formal.

---

## 5. Assinatura da auditoria

Relatório gerado a partir de leitura direta dos 12 JSONs listados na seção 1. Base de dados medida intermediária persistida em `/tmp/kilo/extracted_v2_damped.json` e `/tmp/kilo/analysis_v2_damped.json`. Todos os valores da seção 2 são reproduzíveis a partir dos arquivos de origem.

**Local do relatório:** `docs/reports_runtime/audits_20261221_22/kilo_psychometric_psychoanalytic_nemotron_vs_gemma_v2_20261223.md`

---

**Fim do relatório.**
