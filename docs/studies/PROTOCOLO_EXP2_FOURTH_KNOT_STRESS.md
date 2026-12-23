# Protocolo Experimental EXP-2: Estresse Multi-Regime e Calibração do `FourthKnotRegister` (`sinthoma`)

**Projeto:** OmniMind Native (`fahbrain-omnimind/omnimind-native`)\
**Alvo no código:** `crates/omnimind-spiking/src/pulsional.rs` (`EnergyVector::q_eta`, `FourthKnotRegister::step_with_dt`)\
**Script reprodutível:** `fourth_knot_exp2_stress.py` (sugestão de destino no repositório: `scripts/fourth_knot_exp2_stress.py`)\
**Patch Rust de referência:** `pulsional_fourth_knot_030_006_dwell.patch` (banda `0,30 / 0,06` + `min_dwell_s` configurável + testes de cadência variável)\
**Estatuto epistêmico:** L2–L3 (bancada determinística-estocástica controlada com critérios pré-registrados de falsificação e calibração)

## 1. Motivação e Hipóteses Falsificáveis

Na ablação pareada de `POLO_PULSIONAL_SNN_IIT4_QUIMB_2026.md` (§3.1, $N = 50$ episódios), não houve diferença observável entre `coupled=True, fourth_knot=True` e `coupled=True, fourth_knot=False` ($p = 1{,}0$ em `cbf_violations` e `recovery_steps`). A causa estrutural foi dupla: (i) a perturbação moderada de pulso único era integralmente absorvida pelo amortecimento homeostático linear; e (ii) o horizonte fixo gerava variância nula em `recovery_steps`.

O experimento **EXP-2** testa o registrador de histerese `FourthKnotRegister` sob regimes não-estacionários em que o amortecimento primário sofre degradação ou deriva, avaliando simultaneamente **eficácia estabilizadora** e **custo de histerese** (*chattering* e travamento pós-recuperação).

* **Hipótese Nula ($H_0$):** sob falha parcial de daemon, deriva colorida de `ego_zeta` e jitter de cadência `dt_s`, o braço `coupled_with_knot` não reduz `cbf_violations` em pelo menos $25\%$ frente a `coupled_no_knot` (ou gera instabilidade de chaveamento $> 8$ alternâncias / 100 ciclos).
* **Hipótese Alternativa ($H_1$):** em pelo menos dois regimes de estresse (`R1`–`R3`), `coupled_with_knot` reduz `cbf_violations` em $\ge 25\%$ com $p_{\text{Holm}} < 0{,}01$ e tamanho de efeito não paramétrico $|\delta_{\text{Cliff}}| \ge 0{,}33$, mantendo *chattering* médio $< 2{,}0$ alternâncias / 100 ciclos e sem travamento pós-recuperação (`post_recovery_lock_max <= 100`), **enquanto preserva o resultado nulo no controle moderado `R0`**.

## 2. Equações Espelhadas do Núcleo Rust e Extensões de Calibração

O script reproduz exatamente as equações de `crates/omnimind-spiking/src/pulsional.rs` e adiciona dois controles opcionais independentes de cadência (`0,0` preserva o comportamento legado):

1. **Pressão pulsional convexa ($Q_\eta$):**

   $$
   Q_\eta(t) = \operatorname{clip}_{[0,1]}\!\left(0{,}40\,r_{\text{RAPL}}(t) + 0{,}20\,r_{\text{therm}}(t) + 0{,}20\,r_{\text{press}}(t) + 0{,}20\,r_{\text{noci}}(t)\right)
   $$

   Diferentemente da colinearidade temporária em `loop_engine.rs:1605–1607` (`rapl_norm = pressure_norm = mem_p`), os quatro canais evoluem aqui de modo ortogonalizado para evitar confundimento.
2. **Tensão bruta e filtro passa-baixa EMA opcional (`--tension-ema-tau-s`):**
   * Tensão bruta: $\tau_{\text{raw}}(t) = \max\!\left(|Q_\eta(t) - \zeta(t)|,\, |\text{inc}(t)|\right)$.
   * Se $\tau_{\text{ema}} > 0$: $\alpha_\tau = 1 - e^{-\Delta t / \tau_{\text{ema}}}$, $\tilde{\tau}_t = (1 - \alpha_\tau)\tilde{\tau}_{t-1} + \alpha_\tau\,\tau_{\text{raw}}(t)$ (inicializado em $\tilde{\tau}_0 = \tau_{\text{raw}}(0)$ sem viés de partida a frio). Se $\tau_{\text{ema}} = 0$, $\tilde{\tau}_t = \tau_{\text{raw}}(t)$.
3. **Histerese normalizada no tempo (`step_with_dt`) e dwell mínimo (`--min-dwell-s`):**
   * Chaveamento de Schmitt: ativa se $\tilde{\tau}_t \ge \theta_{\text{on}}$ (default recalibrado: `0,30`); desativa somente se $\tilde{\tau}_t \le \theta_{\text{off}}$ (`0,06`) **e** o tempo acumulado ativo satisfizer $t_{\text{ativo}} \ge t_{\text{dwell}}$ (em segundos).
   * Atualização ativa: $\alpha = 1 - e^{-\Delta t / 3}$, $s_{t+1} = \operatorname{clip}_{[-1,1]}\!\left((1-\alpha)s_t + \alpha(\lambda - 0{,}5\,\text{inc}_t)\right)$.
   * Decaimento inativo: $s_{t+1} = s_t\,e^{-\Delta t / 10}$.

## 3. Desenho Experimental: 4 Regimes × 3 Braços Pareados

Cada regime executa $N = 50$ episódios pareados por *seed* (`seed + r_idx * 10000 + ep`) nos três braços: `frozen_baseline` (`coupled=False`), `coupled_no_knot` (`coupled=True, fourth_knot=False`) e `coupled_with_knot` (`coupled=True, fourth_knot=True`).

| Regime | Horizonte | Fim do estresse | Perturbação injetada | Função no protocolo |
| --- | ---: | ---: | --- | --- |
| `R0_moderate_control` | 120 | `t = 40` | Pulso único moderado (`t ∈ [20, 35]`), amortecimento primário íntegro | Controle negativo: replica a separação nula da §3.1 |
| `R1_async_double_pulse_daemon_fault` | 160 | `t = 100` | Pulso duplo assíncrono (`[20, 42]` e `[62, 84]`) + falha de daemon (`[48, 74]`, `inc ≈ 0,50`, amortecimento primário reduzido a `42%`) | Testa sustentação sob perda temporária de canal regulatório |
| `R2_ou_ego_drift` | 160 | `t = 100` | Deriva de `ego_zeta` por processo Ornstein–Uhlenbeck ($\theta = 0{,}08$, $\sigma = 0{,}085$) + carga senoidal de período 24 (`12,0 s`) | Estressa a banda morta da histerese e mede *chattering* |
| `R3_combined_nonstationary` | 180 | `t = 110` | Falha de daemon + deriva OU em `ego_zeta` + jitter de cadência $\Delta t \sim \mathcal{U}(0{,}25;\,1{,}50)\text{ s}$ | Valida invariância à cadência (`step_with_dt`) sob estresse severo |

## 4. Variáveis Dependentes e Plano Estatístico

Para evitar inflação artificial de *Cohen's d* em regimes determinísticos ou assimétricos, o plano estatístico é integralmente não paramétrico:

1. **Eficácia:** `cbf_violations` ($Q_\eta > 0{,}65$), `integral_excess_q_eta` ($\sum (Q_\eta - 0{,}65)_+ \Delta t$), `peak_q_eta` e `recovery_latency_steps` (passos após `stress_end_step` até sustentar $Q_\eta \le 0{,}50$ por 5 ciclos consecutivos).
2. **Estabilidade de histerese:** `chattering_per_100` (alternâncias de `active` por 100 ciclos), `mean_dwell_cycles` (duração média contígua em `active=True`) e `post_recovery_lock_cycles` (ciclos ainda travados em `active=True` após `stress_end_step + 15`).
3. **Inferência pareada (`coupled_with_knot` vs. `coupled_no_knot`):** teste de permutação pareada com inversão de sinal ($B = 5.000$ a $10.000$ permutações), teste de Wilcoxon pareado com correção de empates, tamanho de efeito **Cliff's $\delta$** e ajuste de multiplicidade **Holm–Bonferroni** sobre os 3 regimes de estresse (`R1`, `R2`, `R3`).

## 5. Matriz de Calibração e Promoção (`--shadow` → Produção)

| Veredito | Critérios objetivos | Ação operacional |
| --- | --- | --- |
| **`GREEN_PROMOTE`** | Redução relativa de `cbf_violations` $\ge 25\%$, $p_{\text{Holm}} < 0{,}01$, $\|\delta_{\text{Cliff}}\| \ge 0{,}33$, *chattering* médio $< 2{,}0 / 100$ ciclos e `post_recovery_lock_max <= 100` | Aprovado para acoplamento limitado em produção |
| **`YELLOW_RECALIBRATE`** | Eficácia atingida, mas *chattering* entre $2{,}0$ e $8{,}0 / 100$ ciclos (ou redução $< 25\%$) | Manter em `--shadow`; ajustar banda $\theta_{\text{on}} - \theta_{\text{off}}$, `min_dwell_s` ou filtro EMA na `tension` |
| **`RED_BLOCK`** | *Chattering* médio $> 8{,}0 / 100$ ciclos ou travamento pós-recuperação $> 100$ ciclos | Bloquear promoção e reverter parâmetros |

### 6.1 Varredura de Banda de Histerese (`min_dwell_s = 0,0 s`, `tension_ema_tau_s = 0,0 s`)

| Banda (`on / off`) | `R0` (`chat`) | `R1` (`viol` / `chat` / status) | `R2` (`viol` / `chat` / status) | `R3` (`viol` / `chat` / status) | Placar `GREEN` |
| --- | ---: | --- | --- | --- | ---: |
| `0,25 / 0,10` | — (`CONTROL_NULL_OK`) | `14,18 → 0,00` / `4,17` (`YELLOW`) | `21,22 → 1,36` / `3,86` (`YELLOW`) | `45,28 → 17,32` / `0,93` (`GREEN`) | `1/3` |
| `0,28 / 0,08` | `1,33` (`CONTROL_NULL_OK`) | `14,18 → 0,00` / `2,17` (`YELLOW`) | `21,22 → 1,66` / `3,15` (`YELLOW`) | `45,28 → 18,86` / `0,89` (`GREEN`) | `1/3` |
| `0,30 / 0,06` | `0,33` (`CONTROL_NULL_OK`) | `14,18 → 0,00` / `1,43` (**`GREEN`**) | `21,22 → 1,90` / `2,67` (`YELLOW`) | `45,28 → 20,44` / `0,79` (**`GREEN`**) | `2/3` |

### 6.2 Varredura de `min_dwell_s` na Banda `0,30 / 0,06` (`tension_ema_tau_s = 0,0 s`)

| `min_dwell_s` | `R0` (`chat` / `lock_max`) | `R1` (`chat` / `lock_max`) | `R2` (`viol` / `chat` / status) | `R3` (`viol` / `chat`) | Placar `GREEN` |
| ---: | --- | --- | --- | --- | ---: |
| `0,0 s` | `0,33` / `0` | `1,43` / `0` (`GREEN`) | `1,90` (`91,0%`) / `2,67` (`YELLOW`) | `20,44` / `0,79` (`GREEN`) | `2/3` |
| `4,0 s` | `0,33` / `0` | `1,43` / `0` (`GREEN`) | `1,80` (`91,5%`) / `2,65` (`YELLOW`) | `20,44` / `0,79` (`GREEN`) | `2/3` |
| `8,0 s` | `0,17` / `64` | `1,25` / `0` (`GREEN`) | `1,74` (`91,8%`) / `2,46` (`YELLOW`) | `20,44` / `0,79` (`GREEN`) | `2/3` |
| `12,0 s` | `0,17` / `64` | `1,25` / `0` (`GREEN`) | `0,60` (`97,2%`) / `2,11` (`YELLOW`) | `20,44` / `0,79` (`GREEN`) | `2/3` |
| **`15,0 s`** | `0,17` / **`64`** | `1,25` / `0` (`GREEN`) | **`0,42` (`98,0%`) / `1,90` (`GREEN`)** | `20,44` / `0,79` (`GREEN`) | **`3/3`** |

**Trade-off do dwell longo:** como a oscilação de `R2` tem período de `12,0 s` (24 passos), o `min_dwell_s` só cruza `chat < 2,0/100` em `15,0 s`, elevando `post_recovery_lock_max` de `0` para `64` em `R0` a partir de `6,0 s`.

### 6.3 Varredura de Filtro EMA na `tension` na Banda `0,30 / 0,06` (`min_dwell_s = 0,0 s`)

| `tension_ema_tau_s` | `R0` (`chat` / `lock_max`) | `R1` (`viol` / `chat` / `lock_max`) | `R2` (`viol` / redução / `chat`) | `R3` (`viol` / redução / `chat`) | Placar `GREEN` |
| ---: | --- | --- | --- | --- | ---: |
| `0,0 s` | `0,33` / `0` | `0,00` / `1,43` / `0` (`GREEN`) | `1,90` (`91,0%`) / `2,67` (`YELLOW`) | `20,44` (`54,9%`) / `0,79` (`GREEN`) | `2/3` |
| `1,0 s` | **`0,00` / `0`** | `0,00` / `0,86` / `44` (`GREEN`) | `1,94` (`90,9%`) / `1,74` (**`GREEN`**) | `21,00` (`53,6%`) / `0,59` (`GREEN`) | **`3/3`** |
| **`2,0 s`** | **`0,00` / `0`** | **`0,00` / `0,62` / `44` (`GREEN`)** | **`0,82` (`96,1%`) / `0,85` (`GREEN`)** | **`22,32` (`50,7%`) / `0,56` (`GREEN`)** | **`3/3`** |
| **`3,0 s`** | **`0,00` / `0`** | `0,00` / `0,62` / `44` (`GREEN`) | **`0,52` (`97,5%`) / `0,69` (`GREEN`)** | `23,60` (`47,9%`) / `0,56` (`GREEN`) | **`3/3`** |
| `4,0 s` | `0,00` / `0` | `0,00` / `0,62` / `44` (`GREEN`) | `1,24` (`94,2%`) / `0,65` (`GREEN`) | `25,28` (`44,2%`) / `0,56` (`GREEN`) | `3/3` |
| `6,0 s` | `0,00` / `0` | `0,00` / `0,62` / `44` (`GREEN`) | `2,90` (`86,3%`) / `0,61` (`GREEN`) | `26,50` (`41,5%`) / `0,56` (`GREEN`) | `3/3` |
| `10,0 s` | `0,00` / `0` | `0,00` / `0,62` / `44` (`GREEN`) | `5,64` (`73,4%`) / `0,60` (`GREEN`) | `29,08` (`35,8%`) / `0,56` (`GREEN`) | `3/3` |

*(Todos os regimes de estresse obtiveram $p_{\text{Holm}} = 0{,}00060$ com $B = 5.000$ permutações; $\delta_{\text{Cliff}} = -1{,}000$ para $\tau_{\text{ema}} \in \{2{,}0;\,3{,}0;\,4{,}0\}\text{ s}$.)*

**Conclusão de calibração:** o ponto **`0,30 / 0,06` + `tension_ema_tau_s = 2,0 s` (`min_dwell_s = 0,0 s`)** domina a fronteira de Pareto: fecha **3/3 `GREEN_PROMOTE`** com *chattering* abaixo de `0,9/100` em todos os regimes de estresse e **zera completamente** o *chattering* (`0,00/100`) e o travamento (`lock_max = 0`) em `R0_moderate_control`. Acima de `3,0 s`, o atraso de fase do filtro degrada progressivamente as violações de `R2` e `R3`. Como trade-off conhecido, o decaimento exponencial do EMA eleva `R1 lock_max` de `0` para `44` (ainda bem abaixo do limite `100`).

## 7. Comandos Reprodutíveis e Promoção para Rust

```bash
# Configuração Pareto-ótima (banda 0,30 / 0,06 + EMA 2,0 s)
python3 scripts/fourth_knot_exp2_stress.py \
  --episodes 50 \
  --seed 20261222 \
  --permutations 10000 \
  --threshold-on 0.30 \
  --threshold-off 0.06 \
  --min-dwell-s 0.0 \
  --tension-ema-tau-s 2.0 \
  --knot-gain 0.05 \
  --out docs/reports_runtime/audits_20261221_22/fourth_knot_exp2_band_030_006_ema2.json

# Aplicação do patch Rust atual (banda 0,30 / 0,06 + min_dwell_s configurável)
git apply pulsional_fourth_knot_030_006_dwell.patch
cargo test -p omnimind-spiking
```

O artefato JSON gerado grava automaticamente todos os parâmetros (`threshold_on`, `threshold_off`, `min_dwell_s`, `tension_ema_tau_s`, `knot_gain`), distribuições por braço e o hash `sha256`, pronto para indexação no *Banco Público Único de Provas*.