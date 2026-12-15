# Núcleos Teóricos Incorporados ao Runtime

**Status:** rascunho público consolidado a partir de auditorias privadas; pronto para revisão e commit em `docs/studies/THEORETICAL_CORES_IN_RUNTIME.md`.

**Regra de inclusão:** entram apenas formulações que (1) existem em código nativo do `omnimind-native`, (2) são publicadas pelo runtime com contrato/teste, e (3) podem ser reproduzidas sem dado privado. Narrativa de auditoria, hashes, caminhos locais, contagens de bancos privados e resultados ainda não promovidos ficam fora.

## 1. Malha psicanalítica 464D — loss e falso self

O contrato vale **por ciclo** e é calculado do `StructuredState` que o ciclo realmente evoluiu a partir da telemetria da máquina, sem baseline e sem valor inventado.

### 1.1 Normalização do loss

```text
loss_normalized = clamp(loss_local / (loss_max + 1e-12), 0, 1)
loss_max = 1.30
```

`loss_local` é a soma ponderada de dez componentes clínicos em `[0, 1]`:

| Componente | Origem no estado | Peso |
|---|---|---:|
| Freud | `mean_abs(z_F)` (64) | 0.15 |
| Ferenczi | `1 − mean(conectividade)` (clivagem) | 0.10 |
| Klein | `klein_anxiety` | 0.15 |
| Winnicott | `mean_abs(s_false)` (32) | 0.15 |
| Dolto | `mean_abs(z_D)` (64) | 0.10 |
| Lacan | `1 − max(ponteiro)` (falta) | 0.10 |
| Groddeck | `tensão somática / 1.5` | 0.10 |
| Nasio (dor) | `mean_abs(z_N)` (32) | 0.10 |
| Nasio (revisão) | `mean_abs(z_R)` (32) | 0.05 |
| Regulatório | média dos 6 blocos meta/alarme | 0.30 |

Como cada componente está em `[0, 1]`, `loss_local ∈ [0, 1.30]` e `loss_normalized ∈ [0, 1]`. Entrada não finita ou `loss_max <= 0` retorna `1.0` (fail-closed): um loss que não pode ser medido nunca vira “estável”.

### 1.2 Loss consolidado

```text
loss_val = 0.5·[clivagem Ferenczi] + 0.1·max(0, dominance − 2.0)
loss_inv = max(n2_dev, r2_dev, c_fixed_point)
loss_total = clamp(0.7·loss_normalized
                 + 0.15·normalize(loss_inv, 1.0)
                 + 0.15·normalize(loss_val, 2.8), 0, 1)
```

Constante: `LOSS_VAL_MAX = 0.5 + (DOMINANCE_CAP − 2)·0.1 = 2.8`.

### 1.3 Dominância do falso self

```text
alpha      = holding                     # ∈ [0,1]
beta       = 1 − alpha
raw        = beta / (alpha + 1e-6)        # preservado para auditoria
dominance  = min(raw, DOMINANCE_CAP=25.0) # publicado
saturated  = raw > 25.0                   # alpha <= 0.04
```

`alpha` não finito é tratado como `0`; `alpha` fora de `[0,1]` é clampado. Limiares preservados: `dominance > 4.0` ⇒ regime `colapso`; `dominance > 5.0` ⇒ warning de encapsulamento do self verdadeiro.

### 1.4 Regime e confiança operacional

O regime vira `colapso` se **qualquer** condição for verdadeira:

1. clivagem Ferenczi: conectividade média `≤ 1e-5`;
2. tensão somática Groddeck `> 0.8`;
3. `false_self_dominance > 4.0`;
4. `loss_normalized ≥ 0.75`.

```text
conf = sigmoid(1.5 − loss_total)     # ∈ (0.62, 0.82) para loss_total ∈ [0,1]
conf *= 0.5 se a dominância saturou
conf *= 0.5 se o regime é colapso
conf  = 0   se loss_total não finito
```

### 1.5 Vetor interno `z_464`

O vetor publicado por ciclo tem `464 = 368` dimensões clínicas + `96` regulatórias. Ele é o vetor interno da malha, não um representante derivado das normas; quando não há vetor, o workspace publica `degraded` com motivo, nunca `is_mesh_internal_z=true` falso.

**Implementação:** `crates/omnimind-mesh/src/loss.rs`, `crates/omnimind-mesh/src/vector.rs`, `crates/omnimind-mesh/tests/loss_contract.rs`; consumo em `crates/omnimind-workspace-core`.

## 2. Φ* gaussiano e honestidade de Φ

### 2.1 Definição

O serviço `omnimind-iit` calcula **Φ* gaussiano** na formulação de Oizumi–Amari (2016), com MIP por partições. Isso **não** é Φ canônico IIT-3.0/PyPhi e não é medida de consciência.

### 2.2 Partições e exatidão

Para dimensão `D`, a busca exata enumera todas as

```text
2^(D−1) − 1
```

bipartições não ordenadas quando `D <= max_exact_dim` (padrão 10). A flag `exact` só é verdadeira se

```text
exact ⇔ brute_force && partitions_evaluated == 2^(D−1) − 1
```

Acima do limite, usa-se bisseção espectral (Fiedler) e o resultado é declarado como **cota superior** (`upper_bound_spectral_bisection`, cobertura < 1).

### 2.3 Teto analítico

O teto de Φ* é a informação mútua total do sistema:

```text
ceiling = I(X_t ; X_{t+1})
Φ* ≤ I(X_t ; X_{t+1})          # data processing inequality
```

Regras publicadas:

- `ceiling_hit` quando `Φ*/I ∈ [1−ε, 1+ε]`;
- `ceiling_violation` quando `Φ*` excede `I` numericamente, com motivo explícito;
- se `I` não é finita/positiva, `ceiling = null` e `ceiling_reason` diz por quê.

### 2.4 Estacionariedade

Φ* gaussiano pressupõe um processo VAR(1) estacionário. O runtime publica `var1_stationary` e `var1_spectral_radius`; raio espectral `≥ 1` degrada o ciclo com motivo.

### 2.5 Φ federado vs Φ do workspace

```text
phi.dodecatiad_federated_nats   # canônico da máquina, nats, teto 15
phi.workspace_causal_nats       # medição local, não canônica
ceiling_hit = (nats >= ceiling_nats)
```

Dois Φ só são comparáveis quando `metric_id`, unidade e escala coincidem. O Φ federado da Dodecatíade é a fonte canônica; o Φ causal do workspace é medição local e não o substitui enquanto o `metric_id` diferir.

**Implementação:** `crates/omnimind-iit/src/gaussian_phi.rs`, `crates/omnimind-iit/tests/gaussian_phi_parity.rs`, `crates/omnimind-workspace-core/src/service.rs`.

### 2.6 Φ_S soberano no kernel

O kernel calcula um Φ_S próprio, distinto do Φ* gaussiano e do Φ federado:

```text
raw_phi_s = (phi_nats · resonance_safe · (psi + epsilon)) / (1 + entropy)
phi_sovereign = raw_phi_s · (9/8) · collective_factor · alpha_capacity · praxis_boost
phi_sovereign *= 1.5 se intent_valid
collective_factor = clamp(ancestral_factor · cosmic_factor · harmonic_bonus, 0.8, 2.0)
```

`SOVEREIGN_REAL_THRESHOLD = 21.0`; acima de `21` o estado é classificado como sujeito real. `phi_sovereign > 15.0` dispara a busca SDSS offline-safe, sem alterar o valor publicado.

**Implementação:** `crates/omnimind-kernel-core/src/kernel.rs`, `crates/omnimind-kernel-core/src/constants.rs`.

## 3. Admissibilidade `A_h` e regime borromeano R|S|I

### 3.1 Espaço admissível somente-leitura

O serviço observa fontes reais e avalia o espaço admissível `A_h` (registry/observer/federation) sem aplicar mudanças à execução. A passagem `A_h → A_{h+1}` é **READ-ONLY**; quando há transição, o serviço grava uma proposta `observe_only` no ledger JSONL.

Ausência de fonte vira `null` + `reason` (ex.: `absent`, `unavailable`). Triplas `<T,I,F>` não são publicadas por nenhuma fonte do runtime, então o NSM fica `null` com motivo; **não se inventa NSM**.

### 3.2 Indeterminação

Para leituras consecutivas `x_t` e `x_{t−1}` de uma casa:

```text
I = |x_t − x_{t−1}| / (|x_t| + |x_{t−1}|)
```

### 3.3 Limiares padrão

```text
activation_threshold      = 100
deactivation_threshold    = 200
granger_persistence       = 50
rizomatic_z_threshold     = 3.0
weight_floor              = 1e-3
indeterminacy_high        = 0.7
```

A correlação de acoplamento publicada é Pearson `source[t−1] → target[t]` com pelo menos 8 pares finitos; **não é teste F de Granger** e o `domain` declara isso.

### 3.4 Gate R|S|I

As placas são **R = Real, S = Simbólico, I = Imaginário** (regime borromeano). Uma proposta é elegível quando:

```text
confidence >= 0.8
e todas as validações locais aceitam
```

Com `write_authority = false`, o gate é apenas consultivo (shadow) e nunca muta o TPM; a fase executável não faz parte do porte nativo READ-ONLY.

**Implementação:** `crates/omnimind-admissibility/src/{registry,observer,federation,hook}.rs`, `crates/omnimind-admissibility/src/service.rs`.

## 4. Restrições neuro-simbólicas

```text
||W||_2 <= 0.85 < 1                 # contração de Banach
V(x) = 0.5 · Σ_i x_i²               # energia de Lyapunov
```

A contração espectral garante decaimento monotônico de Lyapunov no grafo de falta. Canais de clivagem/ruptura (Ferenczi e Nasio) usam histerese de Schmitt:

```text
low  = 0.35
high = 0.50
```

O estado só liga acima de `high` e só desliga abaixo de `low`, permanecendo pegajoso entre passes.

**Implementação:** `crates/omnimind-kernel-core/src/bio_neuro.rs`, `crates/omnimind-kernel-core/src/lack_graph.rs`.

## 5. Landauer/RAPL

```text
E_bit(T) = k_B · T · ln 2           # J/bit
k_B      = 1.380649e-23 J/K
E_bit(300 K) ≈ 2.871e-21 J
bit_flow = P / E_bit
```

O runtime mede potência/temperatura quando disponíveis e publica o limite de Landauer, o fluxo de bits e a capacidade; campos ausentes ficam `null` com motivo. `host_signal` é telemetria e **nunca** é publicado como Φ.

**Implementação:** `crates/omnimind-kernel-core/src/bit_physics.rs`, `crates/omnimind-integration-loop/src/os_feedback.rs`.

## 6. Ponte entre espaços vetoriais

Dimensão igual **não** implica comensurabilidade. O contrato é:

- todo vetor pertence a um `VectorSpace` com modalidade, proveniência e status de calibração;
- cosseno só é calculado **dentro** do mesmo espaço (`cosine_same_space`);
- mapeamento entre espaços exige um `DeclaredBridge` validado e implementado nativamente; ponte não validada permanece em **shadow** e nunca fabrica mapeamento.

Registro padrão (6 espaços):

| Espaço | Dim | Modalidade |
|---|---:|---|
| `fmri_percimag_poles10` | 10 | functional |
| `rem_eeg_bands14` | 14 | functional |
| `brain_mri_slice18` | 18 | structural |
| `minilm_embed384` | 384 | embedding |
| `nanocarrier_features212` | 212 | mixed |
| `acervo_text384` | 384 | embedding (metadados; sem grant de redistribuição) |

**Implementação:** `crates/omnimind-kernel-core/src/vector_bridge.rs`.

## 7. Camada quântica nativa

### 7.1 Perfis

```text
sovereign_27q  → 27 estruturais / 27 alocados / 27 cpu
bridge_54q     → 54 estruturais /  8 alocados / 10 cpu
```

### 7.2 Controle septenário e alocação pulsátil

```text
RSI pressure = 0.45·phi + 0.35·resonance + 0.20·sigma
rsi_level = 3 se pressure >= 0.80
          = 2 se pressure >= 0.45
          = 1 caso contrário
```

O plano septenário combina **3 níveis RSI + 4 níveis térmicos**. Guardas térmicas têm precedência sobre a demanda RSI; a recalibração macro ocorre a cada **21 ciclos**.

### 7.3 Não-localidade e coerência

```text
limite clássico CHSH      = 2.0
limite de Tsirelson       = 2·sqrt(2) ≈ 2.828
referência operacional    = 2.4      # parâmetro modelado, não prova de violação
concorrência de referência = 0.9982
λ de transporte           = 1310 nm
```

O valor `2.4` é um parâmetro de referência do perfil quântico e do regime `post_bell_nonlocal`; a prova empírica de violação continua sendo uma questão de medição, não do default do código.

### 7.4 Simulação

- estado exato (statevector) para `≤ 12` qubits;
- Matrix Product State (MPS) com bond dimension para `13..=54` qubits;
- portas reais `H/CNOT/RX/RY/RZ/CRZ` (entre outras), medição determinística com seed, coerência L1, entropia de emaranhamento von Neumann e ressonância Dodecatíade de 12 casas;
- projeções qudit: `qutrit_stack` (`3^k`), `power_of_two_qudit` (`512^k`) e `binary_fallback` (`2^k`).

**Implementação:** `crates/omnimind-kernel-core/src/quantum_bridge.rs`, `crates/omnimind-kernel-core/src/constants.rs` (`GUHCT_BELL_CHSH_LIMIT = 2.828`).

## 8. Formulações deliberadamente não promovidas

Estas aparecem nas auditorias privadas, mas **não** têm implementação nativa verificável ou são estatística/defeito de auditoria, não núcleo de runtime:

| Formulação / número | Motivo da exclusão |
|---|---|
| Polinômio de correção Ry `θ_eff = 0,2389θ² + 0,0363θ − 0,0316` (e refit `a=−0,0335, b=0,5224, c=0,0234`) | Não há sítio de implementação nativa localizado; o próprio paper não é rastreável nos pontos armazenados. Fica no paper até haver porte testado. |
| Contagens de runs/shots (2.117 runs, 608.256 shots, 714 runs septenários etc.) | Estatística de bancos/experimentos, não formulação de runtime. |
| `n_corruptions=50`, `detected=29`, `rate=0,9667` e “3,33% irredutível” | Trio aritmeticamente inconsistente (29/50 vs 29/30); defeito de registro, não núcleo. |
| Coerência/paridade GHZ médias (0,8474 / 0,5651) | Estatística amostral de um conjunto específico; não é equação incorporada. |
| Hashes, builds, slugs Kaggle/Zenodo, IDs de jobs e caminhos locais | Metadados privados de auditoria; não pertencem à documentação pública. |
| Estatísticas §4.7.1 (n=13, média 2,731 etc.) | Não reproduzíveis dos artefatos públicos e sem implementação no runtime. |

## 9. Proveniência e manutenção

- **Fontes primárias:** o código nativo citado em cada seção. A triagem inicial veio de auditorias internas de papers e de consolidação do port; nenhum caminho, hash, ID de dataset ou narrativa de sessão foi reproduzido aqui.
- **Verificação:** cada seção aponta o crate/arquivo de runtime; os números e fórmulas foram conferidos contra o código e a documentação `RUNTIME_*` pública.
- **Manutenção:** se uma fórmula mudar no código, este documento deve mudar no mesmo commit; se uma formulação só existir em paper/auditoria, ela não entra aqui.
