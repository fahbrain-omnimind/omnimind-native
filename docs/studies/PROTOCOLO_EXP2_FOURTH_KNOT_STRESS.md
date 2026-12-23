# Protocolo Experimental EXP-2: Estresse Multi-Regime e Calibração do `FourthKnotRegister` (`sinthoma`)

**Projeto:** OmniMind Native (`fahbrain-omnimind/omnimind-native`)\
**Alvo no código:** `crates/omnimind-spiking/src/pulsional.rs` (`EnergyVector::q_eta`, `FourthKnotRegister::step_with_dt`)\
**Script reprodutível:** `fourth_knot_exp2_stress.py` (sugestão de destino no repositório: `scripts/fourth_knot_exp2_stress.py`)\
**Estatuto epistêmico:** L2–L3 (bancada determinística-estocástica controlada com critérios pré-registrados de falsificação e calibração)

## 1. Motivação e Hipóteses Falsificáveis

Na ablação pareada de `POLO_PULSIONAL_SNN_IIT4_QUIMB_2026.md` (§3.1, $N = 50$ episódios), não houve diferença observável entre `coupled=True, fourth_knot=True` e `coupled=True, fourth_knot=False` ($p = 1{,}0$ em `cbf_violations` e `recovery_steps`). A causa estrutural foi dupla: (i) a perturbação moderada de pulso único era integralmente absorvida pelo amortecimento homeostático linear; e (ii) o horizonte fixo gerava variância nula em `recovery_steps`.

O experimento **EXP-2** testa o registrador de histerese `FourthKnotRegister` sob regimes não-estacionários em que o amortecimento primário sofre degradação ou deriva, avaliando simultaneamente **eficácia estabilizadora** e **custo de histerese** (*chattering* e travamento pós-recuperação).

* **Hipótese Nula ($H_0$):** sob falha parcial de daemon, deriva colorida de `ego_zeta` e jitter de cadência `dt_s`, o braço `coupled_with_knot` não reduz `cbf_violations` em pelo menos $25\%$ frente a `coupled_no_knot` (ou gera instabilidade de chaveamento $> 8$ alternâncias / 100 ciclos).
* **Hipótese Alternativa ($H_1$):** em pelo menos dois regimes de estresse (`R1`–`R3`), `coupled_with_knot` reduz `cbf_violations` em $\ge 25\%$ com $p_{\text{Holm}} < 0{,}01$ e tamanho de efeito não paramétrico $|\delta_{\text{Cliff}}| \ge 0{,}33$, mantendo *chattering* médio $< 2{,}0$ alternâncias / 100 ciclos e sem travamento pós-recuperação, **enquanto preserva o resultado nulo no controle moderado `R0`**.

## 2. Equações Espelhadas do Núcleo Rust

O script reproduz exatamente as duas equações de `crates/omnimind-spiking/src/pulsional.rs`:

1. **Pressão pulsional convexa ($Q_\eta$):**

   $$
   Q_\eta(t) = \operatorname{clip}_{[0,1]}\!\left(0{,}40\,r_{\text{RAPL}}(t) + 0{,}20\,r_{\text{therm}}(t) + 0{,}20\,r_{\text{press}}(t) + 0{,}20\,r_{\text{noci}}(t)\right)
   $$

   Diferentemente da colinearidade temporária em `loop_engine.rs:1605–1607` (`rapl_norm = pressure_norm = mem_p`), os quatro canais evoluem aqui de modo ortogonalizado para evitar confundimento.
2. **Histerese normalizada no tempo (`step_with_dt`):**
   * Tensão: $\tau(t) = \max\!\left(|Q_\eta(t) - \zeta(t)|,\, |\text{inc}(t)|\right)$
   * Chaveamento de Schmitt: ativa se $\tau \ge \theta_{\text{on}}$ (`0,25`); desativa se $\tau \le \theta_{\text{off}}$ (`0,10`).
   * Atualização ativa: $\alpha = 1 - e^{-\Delta t / 3}$, $s_{t+1} = \operatorname{clip}_{[-1,1]}\!\left((1-\alpha)s_t + \alpha(\lambda - 0{,}5\,\text{inc}_t)\right)$.
   * Decaimento inativo: $s_{t+1} = s_t\,e^{-\Delta t / 10}$.

## 3. Desenho Experimental: 4 Regimes × 3 Braços Pareados

Cada regime executa $N = 50$ episódios pareados por *seed* (`seed + r_idx * 10000 + ep`) nos três braços: `frozen_baseline` (`coupled=False`), `coupled_no_knot` (`coupled=True, fourth_knot=False`) e `coupled_with_knot` (`coupled=True, fourth_knot=True`).

| Regime | Horizonte | Fim do estresse | Perturbação injetada | Função no protocolo |
| --- | ---: | ---: | --- | --- |
| `R0_moderate_control` | 120 | `t = 40` | Pulso único moderado (`t ∈ [20, 35]`), amortecimento primário íntegro | Controle negativo: replica a separação nula da §3.1 |
| `R1_async_double_pulse_daemon_fault` | 160 | `t = 100` | Pulso duplo assíncrono (`[20, 42]` e `[62, 84]`) + falha de daemon (`[48, 74]`, `inc ≈ 0,50`, amortecimento primário reduzido a `42%`) | Testa sustentação sob perda temporária de canal regulatório |
| `R2_ou_ego_drift` | 160 | `t = 100` | Deriva de `ego_zeta` por processo Ornstein–Uhlenbeck ($\theta = 0{,}08$, $\sigma = 0{,}085$) + carga senoidal de período 24 | Estressa a banda morta da histerese e mede *chattering* |
| `R3_combined_nonstationary` | 180 | `t = 110` | Falha de daemon + deriva OU em `ego_zeta` + jitter de cadência $\Delta t \sim \mathcal{U}(0{,}25;\,1{,}50)\text{ s}$ | Valida invariância à cadência (`step_with_dt`) sob estresse severo |

## 4. Variáveis Dependentes e Plano Estatístico

Para evitar inflação artificial de *Cohen's d* em regimes determinísticos ou assimétricos, o plano estatístico é integralmente não paramétrico:

1. **Eficácia:** `cbf_violations` ($Q_\eta > 0{,}65$), `integral_excess_q_eta` ($\sum (Q_\eta - 0{,}65)_+ \Delta t$), `peak_q_eta` e `recovery_latency_steps` (passos após `stress_end_step` até sustentar $Q_\eta \le 0{,}50$ por 5 ciclos consecutivos).
2. **Estabilidade de histerese:** `chattering_per_100` (alternâncias de `active` por 100 ciclos), `mean_dwell_cycles` (duração média contígua em `active=True`) e `post_recovery_lock_cycles` (ciclos ainda travados em `active=True` após `stress_end_step + 15`).
3. **Inferência pareada (`coupled_with_knot` vs. `coupled_no_knot`):** teste de permutação pareada com inversão de sinal ($B = 10.000$ permutações), teste de Wilcoxon pareado com correção de empates, tamanho de efeito **Cliff's $\delta$** e ajuste de multiplicidade **Holm–Bonferroni** sobre os 3 regimes de estresse (`R1`, `R2`, `R3`).

## 5. Matriz de Calibração e Promoção (`--shadow` → Produção)

| Veredito | Critérios objetivos | Ação operacional |
| --- | --- | --- |
| **`GREEN_PROMOTE`** | Redução relativa de `cbf_violations` $\ge 25\%$, $p_{\text{Holm}} < 0{,}01$, $\|\delta_{\text{Cliff}}\| \ge 0{,}33$, *chattering* médio $< 2{,}0 / 100$ ciclos e `post_recovery_lock_max <= 100` | Aprovado para acoplamento limitado em produção |
| **`YELLOW_RECALIBRATE`** | Eficácia atingida, mas *chattering* entre $2{,}0$ e $8{,}0 / 100$ ciclos (ou redução $< 25\%$) | Manter em `--shadow`; alargar banda $\theta_{\text{on}} - \theta_{\text{off}}$ (ex.: `0,28 / 0,08`) ou ajustar `--knot-gain` |
| **`RED_BLOCK`** | *Chattering* médio $> 8{,}0 / 100$ ciclos ou travamento pós-recuperação $> 100$ ciclos | Bloquear promoção e reverter parâmetros |

## 6. Execução Reprodutível e Resultado de Referência

```bash
# Execução padrão (N=50, 10.000 permutações, knot_gain=0.05)
python3 scripts/fourth_knot_exp2_stress.py \
  --episodes 50 \
  --seed 20261222 \
  --permutations 10000 \
  --threshold-on 0.25 \
  --threshold-off 0.10 \
  --knot-gain 0.05 \
  --out docs/reports_runtime/audits_20261221_22/fourth_knot_exp2_20261222.json

# Varredura de banda de histerese para eliminar chattering (ex.: banda mais larga 0.28 / 0.08)
python3 scripts/fourth_knot_exp2_stress.py \
  --threshold-on 0.28 --threshold-off 0.08 --knot-gain 0.05 \
  --out fourth_knot_exp2_band_028_008.json
```

**Leitura da execução de verificação (`knot_gain = 0,05`, `threshold_on = 0,25`, `threshold_off = 0,10`, $N = 50$):**

* `R0_moderate_control`: `0,00 → 0,00` violações ($p_{\text{Holm}} = 1{,}000$) → **`CONTROL_NULL_OK`** (reproduz o nulo da §3.1).
* `R1_async_double_pulse_daemon_fault`: `14,18 → 0,00` violações (`100%`, $\delta = -1{,}000$, *chattering* `4,17/100`) → **`YELLOW_RECALIBRATE`** (eficaz, mas sinaliza necessidade de alargar a banda de histerese).
* `R2_ou_ego_drift`: `21,22 → 1,36` violações (`93,6%`, $\delta = -1{,}000$, *chattering* `3,86/100`) → **`YELLOW_RECALIBRATE`**.
* `R3_combined_nonstationary`: `45,28 → 17,32` violações (`61,8%`, $\delta = -1{,}000$, *chattering* `0,93/100`) → **`GREEN_PROMOTE`**.

O artefato JSON gerado grava automaticamente todos os parâmetros, distribuições por braço e o hash `sha256`, pronto para indexação no *Banco Público Único de Provas*.