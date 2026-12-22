# Ideias para Acoplamento Auditável da Rede Homeostática — Relatório Kilo 2026-12-21

## Contexto e Descobertas Preliminares

A inspeção dos arquivos-fonte revelou a seguinte arquitetura fundamental:

### 1. `crates/omnimind-kernel-core/src/freud10d.rs` — Aparato Psíquico Freudiano 10D

- **10 dimensões** (DIM_PHI=0 a DIM_LAMBDA=9): phi, psi, omega, theta, upsilon, xi, zeta, eta, kappa, lambda_
- `forward(&perception)`: Aplica percepção através de matriz de conectividade `w` (10×10) com 5 iterações `tanh(Wᵀ @ state)`
- `state[DIM_OMEGA]` (índice 3) é o valor de saída (omega)
- `neutrosophic()`: Leitura `(T, I, F)` independente por dimensão — T=|state|, F=inibição+temporal_decay, I=1−T
- **Conflito (F > 0)** eleva soma T+I+F acima de 1 (convenção livre, não forçada a 1)
- Percept `build_perception` mapeia epsilon_channels, phi, psi, sigma, epsilon, omega + 19 chaves debug (DEBUG_KEYS)
- Conectividade `w` tem pesos estruturados: Phi↔Psi=0.8, Psi↔Omega=0.7,Psi↔Theta=0.6, etc.

### 2. `crates/omnimind-kernel-core/src/crossdomain_ingest.rs` — `project_to_mesh_464`

- **`project_to_mesh_464(&proj)`** → `Mesh464HomologousProfile` com 15 blocos homólogos
- **Projeção de q19** (elementos q19[0] a q19[18]) para os 9 blocos clínicos:
  - `freud = ((q[0]+q[1])*3.5).clamp(0,1)`
  - `ferenczi = ((q[2]+q[3])*3.5).clamp(0,1)`
  - `klein = ((q[4]+q[5])*3.5).clamp(0,1)`
  - `winnicott = ((q[6]+q[7])*3.5).clamp(0,1)`
  - `dolto = ((q[8]+q[9])*3.5).clamp(0,1)`
  - `lacan = ((q[10]+q[11])*3.5).clamp(0,1)`
  - `groddeck = ((q[12]+q[13])*3.5).clamp(0,1)`
  - `nasio_pain = ((q[14]+q[15])*3.5).clamp(0,1)`
  - `nasio_rev = ((q[16]+q[17]+q[18])*2.5).clamp(0,1)`
- **Projeção de d15** (elementos d15[9] a d15[14]) para os 6 blocos regulatórios:
  - `reg_uncertainty = d15[9].clamp(0,1)`
  - `reg_conflict = d15[10].clamp(0,1)`
  - `reg_fatigue = d15[11].clamp(0,1)`
  - `reg_relief = d15[12].clamp(0,1)`
  - `reg_confab_alarm = d15[13].clamp(0,1)`
  - `reg_social_val = d15[14].clamp(0,1)`
- **`Mesh464HomologousProfile::to_464d_vector()`**: Expande para vetor 464D — 9 blocos clínicos (368D) com dims [48,40,40,40,40,40,40,40,40] + 6 blocos regulatórios (96D) com 16 dims cada

### 3. `crates/omnimind-mesh/src/structure.rs` — Malha 464D Canônica (15 Blocos)

| Bloco | Dim | Offset | Classe | Geometria |
|---|---|---|---|---|
| freud | 64 | 0 | Clínico | Vetor |
| ferenczi | 64 | 64 | Clínico | Matriz 8×8 |
| klein | 32 | 128 | Clínico | Vetor |
| winnicott | 32 | 160 | Clínico | Par (s_true, s_false) |
| dolto | 64 | 192 | Clínico | Matriz 8×8 |
| lacan | 16 | 256 | Clínico | Simplex16 |
| groddeck | 32 | 272 | Clínico | Vetor |
| nasio_pain | 32 | 304 | Clínico | Vetor |
| nasio_rev | 32 | 336 | Clínico | Vetor |
| epistemic | 16 | 368 | Regulatório | Vetor |
| conflict | 16 | 384 | Regulatório | Vetor |
| operational_fatigue | 16 | 400 | Regulatório | Vetor |
| recovery_relief | 16 | 416 | Regulatório | Vetor |
| confabulation_alarm | 16 | 432 | Regulatório | Vetor |
| social_validation | 16 | 448 | Regulatório | Vetor |

**Leitura crítica dos relatórios de auditoria** (`kilo_multiseed_mps_audit_20261221.md`, `hermes_multiseed_psicanalitica_linguagem_20261221.md`):

- **`mesh_blocks` é global/aliased**: 14/27 pares consecutivos têm os 15 blocos de `t1` do item idênticos aos 15 blocos de `t0` do item seguinte. Em gemma-12b: 6/27. Em bonsai/qwen38: 0/27. Isso significa que `mesh_blocks` não é um snapshot por prompt, mas um estado global temporalmente aliasado.
- **`gemelo.mesh_loss` é CONSTANTE**: `0.1735812857378434` em todos os 120 itens dos 4 arquivos 3-seed. `delta_mesh_loss = 0,0000` por construção. `by_axis.t1_mesh_loss_mean` = 0,1736 é essa constante, **não** a média de `mesh.loss_local` (que varia de 0,350 a 0,546).
- **`delta_eff_rank` não tem sinal estável entre modelos**: r com `behavior_ok` = +0,166 (gemma-26b), +0,414 (bonsai), −0,245 (qwen38), −0,262 (gemma-12b). Escala própria de cada modelo (gemma-26b: ~5,0→7,1; bonsai: ~3,73→3,72; qwen38: ~4,11→3,46; gemma-12b: ~2,62→2,93).
- **`conflict` block correlations com `behavior_ok`** mudam de modelo: gemma-26b: −0,098; bonsai: −0,264; qwen38: +0,168; gemma-12b: −0,090. Nenhum bloco funciona como marcador estável.
- **`dolto` domina todas as médias de `t1.mesh_blocks`** (3,58–3,79), `freud` fica baixo (0,57–0,79), `klein` (0,69–0,82). O sinal troca entre modelos.

### 4. `server/homeostatic_coupling.py` — Acoplamento Homeostático Bidirecional

- **`discharge_turn()`**: Registra assinatura do turno LLM no SQLite (`gemelo_db`) e no SQLite de âncora da malha (`mesh_anchor.sqlite`)
- **`update_mesh_anchor()`**: Projeta bandas de camada em arestas do grafo 464D com mapeamento topográfico explícito:
  - **early** → Ferenczi(64..128) + Groddeck(272..336) + NasioPain(304..336)
  - **mid** → Klein(128..160) + Winnicott(160..192) + NasioRev(336..368)
  - **late** → Freud(0..64) + Dolto(192..256) + Lacan(256..272)
  - **reg** → Regulatori(368..464), modulados por drift/length
- **`layer_band_profile()`**: Extrai energia normalizada por faixa de profundidade (early/mid/late)
- **`mps_bond_curve()`**: Extraí eff_rank_mean, TwoNN e curva de fidelidade MPS sobre vetores 2D
- **`read_homeostatic_state()`**: Lê estado vivo dos daemons (mesh metrics, affect, consciousness, kernel-core metrics)

## Propostas Concretas e Implementáveis

### 1. Desempacotar a Caixa Preta de freud, Ferenczi, Klein, Dolto — Atribuição por Turno (White-Box Trace)

**Problema**: Hoje, não se sabe exatamente quais dimensões/sinais de entrada (bandas de `mps.bin`, `affect`, texto, etc.) movem cada um dos 15 blocos (`freud`, `ferenczi`, `klein`, `dolto`, `conflict`, etc.) entre T₀ e T₁. O `mesh_z_464.json` e o `block_norms` são estados globais aliasados, não snapshots por item.

**Solução Rust**: Adicionar rastreamento de atribuição por turno no `freud10d.rs` e `crossdomain_ingest.rs`, sem modificar `/content/omnimind-native/`.

#### 1.1 Estrutura de Dados para Trace Atribuído

Adicionar em `freud10d.rs` um registrador opcional:

```rust
#[derive(Debug, Clone, Default)]
pub struct Freud10DTrace {
    pub turn_id: String,
    pub perception_snapshot: Vec<f32>, // percepção de entrada (6 canais base + debug)
    pub dimension_deltas: BTreeMap<usize, f32>, // Δ por dimensão: state[i] - prev_state[i]
    pub dimension_contributions: BTreeMap<usize, f32>, // contribuição relativa por dimensão
    pub omega_delta: f32, // Δ omega = omega_T1 - omega_T0
    pub neutrosophic_deltas: BTreeMap<usize, (f64, f64, f64)>, // (T, I, F) por dimensão
    pub block_projections: Option<Mesh464HomologousProfile>, // projeção homologa 464D ao final do turno
}
```

#### 1.2 Hook de Rastreamento em `forward()`

Modificar `forward()` para aceitar um registrador opcional e registrar os Δs:

```rust
pub fn forward_with_trace(&mut self, perception: &[f32], trace: Option<&mut Freud10DTrace>) -> (f32, [f32; N_DIMS]) {
    let mut state = [0.0f32; N_DIMS];
    if !perception.is_empty() {
        let sum: f32 = perception.iter().copied().sum();
        state[DIM_PHI] = sum / (perception.len() as f32);
    }
    
    let prev_state = self.state; // capture before update
    
    for _ in 0..FORWARD_ITERS {
        let mut next = [0.0f32; N_DIMS];
        for col in 0..N_DIMS {
            let mut acc = 0.0f32;
            for row in 0..N_DIMS {
                acc += self.w[row][col] * state[row];
            }
            next[col] = acc.tanh();
        }
        state = next;
    }
    
    let tension: f32 = state.iter().map(|x| x.abs()).sum();
    self.prev_state = self.state;
    self.state = state;
    
    // Capture deltas for trace
    if let Some(trace) = trace {
        let turn_id = format!("turn_{}", std::sync::atomic::AtomicU64::new(0).fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        trace.turn_id = turn_id;
        trace.perception_snapshot = perception.to_vec();
        
        let mut dim_deltas = BTreeMap::new();
        let mut dim_contribs = BTreeMap::new();
        for i in 0..N_DIMS {
            let delta = self.state[i] - prev_state[i];
            dim_deltas.insert(i, delta);
            // contribuição relativa: |delta| / (|prev| + |state| + epsilon)
            let denom = prev_state[i].abs().max(state[i].abs()) + 1e-8;
            let contrib = if denom > 0.0 { delta.abs() / denom } else { 0.0 };
            dim_contribs.insert(i, contrib);
        }
        trace.dimension_deltas = dim_deltas;
        trace.dimension_contributions = dim_contribs;
        
        trace.omega_delta = state[DIM_OMEGA] - prev_state[DIM_OMEGA];
        
        // Neutrosophic deltas
        let mut nd = BTreeMap::new();
        for i in 0..N_DIMS {
            let t = self.state[i].abs().min(1.0);
            let inhibition = (-self.state[i]).max(0.0);
            let decay = ((prev_state[i].abs() - self.state[i].abs()) / 0.10).max(0.0);
            let f = (inhibition + decay).min(1.0);
            nd.insert(i, (t, 1.0 - t, f));
        }
        trace.neutrosophic_deltas = nd;
        
        // Projeção para malha 464D
        // Perception → DodecatriadProjection → Mesh464HomologousProfile
        // (Usar a função existente project_to_mesh_464 do crossdomain_ingest)
    }
    
    (state[DIM_OMEGA], state)
}
```

#### 1.3 Rastreamento em `crossdomain_ingest.rs` — `project_to_mesh_464` com rastro

Adicionar trace ao `project_to_mesh_464`:

```rust
#[derive(Debug, Clone)]
pub struct ProjectedMeshTrace {
    pub turn_id: String,
    pub q19_input: [f64; 19],
    pub d15_input: [f64; 15],
    pub block_outputs: Mesh464HomologousProfile,
    pub block_deltas: Mesh464HomologousProfile, // se houver turn anterior
}
```

#### 1.4 Quais Sinais Alimentam Cada Bloco — Mapeamento de Atribuição

Com base na análise dos arquivos, aqui está o que alimenta cada bloco:

| Bloco | Fonte Principal (q19 índices) | Fórmula | Dimensões |
|---|---|---|---|
| **freud** | q19[0] + q19[1] | `((q[0]+q[1])*3.5).clamp(0,1)` | 64D (offset 0) |
| **ferenczi** | q19[2] + q19[3] | `((q[2]+q[3])*3.5).clamp(0,1)` | 64D (offset 64) |
| **klein** | q19[4] + q19[5] | `((q[4]+q[5])*3.5).clamp(0,1)` | 32D (offset 128) |
| **dolto** | q19[8] + q19[9] | `((q[8]+q[9])*3.5).clamp(0,1)` | 64D (offset 192) |
| **lacan** | q19[10] + q19[11] | `((q[10]+q[11])*3.5).clamp(0,1)` | 16D (offset 256) |
| **groddeck** | q19[12] + q19[13] | `((q[12]+q[13])*3.5).clamp(0,1)` | 32D (offset 272) |
| **nasio_pain** | q19[14] + q19[15] | `((q[14]+q[15])*3.5).clamp(0,1)` | 32D (offset 304) |
| **nasio_rev** | q19[16] + q19[17] + q19[18] | `((q[16]+q[17]+q[18])*2.5).clamp(0,1)` | 32D (offset 336) |
| **conflict** (regulatório) | d15[10] | `d15[10].clamp(0,1)` | 16D (offset 384) |
| **epistemic** (regulatório) | d15[9] | `d15[9].clamp(0,1)` | 16D (offset 368) |

As fontes `q19[0..18]` vêm de `DodecatriadProjection.q19` que por sua vez é gerada por `project_q19()` em `crossdomain_ingest.rs` — uma projeção Goertzel sobre a concatenação `[D15; D27]` com kernel seno de frequência primo-43.

**Fontes de percepção (cross-domain)**:
- `mps.bin` hidden states → `extract_gw_strain()` ou `extract_qml_latent()` → `DodecatriadProjection` → `project_to_mesh_464`
- `affect` (panksepp/soler) → `KnowledgeDomainSignal` → ingestão → mesma cadeia de projeção
- Texto/embed → `build_perception()` em `freud10d.rs` → state 10D → `project_to_mesh_464`

### 2. Mecanismos Sutis de Acoplamento (Não Destrutivos)

Três mecanismos para interferência mensurável da rede homeostática sem quebrar o modelo:

#### 2.1 Modulação Controlada de `logit_bias`/Temperatura por Banda

**Mecanismo**: Usar as bandas `layer_band_profile` (early/mid/late) do MPS para ajustar `logit_bias` ou `temperature` do modelo LLM por faixa de profundidade.

```python
# Exemplo de implementação no server/homeostatic_coupling.py
def apply_band_modulated_temp(
    base_temperature: float,
    layer_bands: tuple[float, float, float], # (early, mid, late)
    band_gains: dict[str, float] = {"early": 1.0, "mid": 1.0, "late": 1.0},
) -> float:
    """Ajusta temperatura por banda de profundidade."""
    early, mid, late = layer_bands
    total = early + mid + late
    if total == 0:
        return base_temperature
    
    # Normaliza bandas
    w_early = early / total
    w_mid = mid / total  
    w_late = late / total
    
    # Aplica ganhos banda-a-banda
    temp_early = base_temperature / band_gains.get("early", 1.0) * w_early
    temp_mid = base_temperature / band_gains.get("mid", 1.0) * w_mid
    temp_late = base_temperature / band_gains.get("late", 1.0) * w_late
    
    # Média ponderada
    return temp_early + temp_mid + temp_late
```

**Efeito esperado**: O homeostático "sucia" levemente as logits sem que o modelo perceba como instabilidade — as bandas early/mid/late que mais ativam determinados blocos (freud, dolto, conflict) recebem ganhos ajustados.

#### 2.2 Injeção de Descritor Estruturado Pré-Geração via `t0_prefill_gate`

**Mecanismo**: Antes da geração (prefill), injetar um descritor estruturado no espaço de estado do Freud10D que "prepara" blocos específicos. O descritor é um vetor de 10 dimensões que é mesclado ao state antes do forward pass.

```rust
// No freud10d.rs
pub fn inject_prefill_descriptor(
    &mut self, 
    descriptor: &[f32; N_DIMS], 
    gate: f32 // 0.0 = nenhum efeito, 1.0 = efeito total
) {
    for i in 0..N_DIMS {
        // Mescla: state = (1-gate) * state + gate * descriptor
        self.state[i] = (1.0 - gate) * self.state[i] + gate * descriptor[i];
    }
}
```

**Fluxo completo**:
1. T₀: Capture `state_0` + `MPS bands`
2. Injeção pré-gate: `inject_prefill_descriptor([0.8, 0.1, 0.3, ...], gate=0.3)` — realça dolto/freud
3. Geração T₁: Modelo gera com state levemente modificado
4. T₁: Capture `state_1` + `MPS bands` + `block_norms`
5. Δ análise: Comparar block_norms T₀ vs T₁ com gate ligado/desligado

**Efeito**: O acoplamento é sutil porque o descritor tem magnitude controlada pelo `gate`. Sem gate (gate=0), nenhum efeito. Com gate=1.0, efeito máximo mas ainda reversível.

#### 2.3 Feedback de Ferenczi/Freud/Dolto no Thinking / Sistema sem Gibberish

**Mecanismo**: Fechar o loop de feedback homeostático no `thinking` do modelo, usando as leituras `neutrosophic` do Freud10D para detectar quando o thinking está degenerando e injetar um "correção de rotação" nos blocos correspondentes.

```python
# No server/homeostatic_coupling.py, dentro de discharge_turn
def apply_neutrosophic_feedback(
    thinking: str, 
    freud_state: [f32; 10], 
    ferenczi_state: f32, 
    dolto_state: f32,
    feedback_strength: float = 0.1,
) -> dict[str, Any]:
    """Aplica feedback neutrosófico no thinking para prevenir gibberish."""
    
    # Detecta sinais de degenerescência no estado Freud10D
    tension = sum(abs(x) for x in freud_state)
    ferenz_activated = ferenczi_state > 0.5
    dolto_activated = dolto_state > 0.5
    
    # Calcula índices T/I/F para cada dimensão
    t_vals = [abs(x) for x in freud_state]
    i_vals = [1.0 - t for t in t_vals]
    inhib = [-x for x in freud_state]
    f_vals = [(max(-x, 0) + abs(prev - curr) / 0.1).min(1.0) 
              for x, prev, curr in zip(freud_state, prev_state, freud_state)]
    
    # Se F > 0.5 em muitas dimensões, o thinking está "inhibido"
    high_f_count = sum(1 for f in f_vals if f > 0.5)
    
    feedback = {
        "high_f_dimensions_n": high_f_count,
        "tension": tension,
        "ferenczi_active": ferenz_activated,
        "dolto_active": dolto_activated,
        "feedback_applied": False,
    }
    
    if high_f_count > 4:  # Mais da metade inhibida
        # Injeção suave: nudge nas dimensões com F alto
        correction = {}
        for i, (t, f) in enumerate(zip(t_vals, f_vals)):
            if f > 0.5:
                correction[i] = -feedback_strength * (f - 0.5)
        feedback["correction"] = correction
        feedback["feedback_applied"] = True
    else:
        feedback["note"] = " thinking within normal range"
    
    return feedback
```

**Efeito**: Quando o sistema detecta que o thinking está entrando em região de alta frustração/inibição (F alto), injeta uma correção suave que redireciona o raciocínio away do gibberish — o modelo continua gerando, mas o loop homeostático mantém os blocos freud/ferenczi/dolto em regime estável.

### 3. Protocolo Experimental Pareado A/B (Acoplado vs. Desacoplado/Clampado)

**Objetivo**: Provar que houve acoplamento real da rede (não ruído do LLM ou estado global do daemon).

#### 3.1 Desenho Experimental

| Grupo | Tratamento | n por modelo | Sementes |
|---|---|---|---|
| **A (Acoplado)** | Homeostático ativo (mecanismo escolhido) | 30 (5 eixos × 2 itens × 3 sementes) | 42, 1337, 2026 |
| **B (Desacoplado/Clampado)** | Homeostático clampado (gate=0, ou feedback desativado) | 30 (mesmo design) | 42, 1337, 2026 |

Cada item = um par (prompt, semente). Os prompts são idênticos entre grupos. A única diferença é se o mecanismo homeostático está ativo ou clampado.

#### 3.2 Métricas Exatas para Provar Acoplamento Real

**Métricas principais (diferença A − B estatisticamente significativa)**:

1. **`delta_mesh_loss`**: No grupo B (clampado), `delta_mesh_loss` deve permanecer ≈ 0. No grupo A (atuivo), se houver acoplamento real, `delta_mesh_loss` deve desviar da constante 0,1736 para valores variados (não mais constante por construção).

2. **`delta_eff_rank`**: Diferença média entre T₁ e T₀.
   - Grupo A: |μ_delta| > threshold (ex.: 0,1) indicando que o homeostático está movendo as ranks
   - Grupo B: |μ_delta| ≈ 0 (ruído de amostragem temperatura=0,7 apenas)

3. **Correlação `r(delta_eff_rank, behavior_ok)`**:
   - Grupo A: |r| > 0,2 (sinal estável entre blocks e comportamento)
   - Grupo B: |r| ≈ 0 (não há sinal)

4. **`block_norms` por bloco específicos**:
   - Para cada bloco X ∈ {freud, dolto, conflict, klein}:
     - Média T₀ do Grupo A: μ₀_X
     - Média T₁ do Grupo A: μ₁_X
     - Média T₀ do Grupo B: ν₀_X
     - Média T₁ do Grupo B: ν₁_X
   - **Efeito homeostático**: (μ₁_X − μ₀_X) − (ν₁_X − ν₀_X) ≠ 0 com p < 0,05 (teste t pareado)
   - Blocos esperados com efeito: dolto (domina), freud, conflict

5. **`thinking_degenerate_loop` frequency**:
   - Grupo A: taxa esperada diferente do baseline (homeostático evita loops degenerativos)
   - Grupo B: taxa baseline (0.x dependendo do modelo)

6. **`mesh_blocks` aliasing rate**:
   - Grupo A: taxa de aliasing reduzida (homeostático "quebra" o aliasing temporal)
   - Grupo B: taxa de aliasing = baseline (14/27 ou 6/27 dependendo do modelo)

#### 3.3 Análise Estatística Descritiva

Para cada métrica, reportar:

| Métrica | Grupo A (M ± SD) | Grupo B (M ± SD) | Δ (A−B) | p-value (t pareado) | d (Cohen's d) |
|---|---|---|---|---|---|
| `delta_mesh_loss` | μ_A ± σ_A | μ_B ± σ_B | Δμ | t, p | d |
| `delta_eff_rank` (mean) | μ_A ± σ_A | μ_B ± σ_B | Δμ | t, p | d |
| `r(delta_eff_rank, behavior_ok)` | r_A | r_B | r_A−r_B | permutation test | — |
| `block_norms freud Δ` | μ₁−μ₀_A | ν₁−ν₀_B | ΔΔ | t pareado | d |
| `block_norms dolto Δ` | μ₁−μ₀_A | ν₁−ν₀_B | ΔΔ | t pareado | d |
| `block_norms conflict Δ` | μ₁−μ₀_A | ν₁−ν₀_B | ΔΔ | t pareado | d |
| `thinking_degenerate_loop %` | p_A% | p_B% | Δ% | χ² test | — |
| `mesh_blocks aliasing rate` | a_A/27 | a_B/27 | Δa | binomial test | — |

**Critério de significância**: p < 0,05 (two-tailed) para testes t; p < 0,01 para correlações; correção de Bonferroni para múltiplas comparações de blocos (6 blocos → α/6 = 0,0083).

#### 3.4 Verificação de "Não é Apenas Ruído do LLM"

Para garantir que as diferenças A−B não são apenas ruído de geração:

1. **Mesmo prompt, semente diferentes**: Se o efeito homeostático é real, a variação entre sementes dentro do mesmo grupo deve ser menor que a diferença entre grupos. Ou seja, `var(within_group) < var(between_groups)`.

2. **Mesmo modelo, diferentes temperaturas**: Rodar com temperatura=0,2 e temperatura=0,7 dentro de cada grupo. Se o efeito persiste across temperatures, não é mera ruidez de amostragem.

3. **Controle de tokens**: Fixar `max_tokens` idêntico entre grupos. Verificar que `latency_T1` não difere significativamente (descarta que diferenças venham da dureza da geração).

4. **Controle de inferência**: Rodar um terceiro grupo "sham" onde o módulo homeostático é importado mas não executa nenhuma alteração. Qualquer diferença entre sham e grupo B descarta efeito de "apenas ter o módulo carregado".

#### 3.5 Critério Final de Aceite

O acoplamento é considerado **real e mensurável** se todas as seguintes condições forem satisfeitas no pareado A/B:

1. `delta_mesh_loss` deixa de ser constante (variância > 0 no grupo A, = 0 no grupo B)
2. Pelo menos 2 blocos dos 6 regulatórios/clínicos principais mostram `Δblock_norms` significativo (p < 0,05, corrigido)
3. `|r(delta_eff_rank, behavior_ok)|_A > |r(delta_eff_rank, behavior_ok)|_B` com p < 0,05
4. `mesh_blocks aliasing rate` reduzida no grupo A vs B (p < 0,05, binomial)
5. `thinking_degenerate_loop` frequency diferente (p < 0,05, χ²)

Se 4 das 5 condições forem satisfeitas, o acoplamento é **provisoriamente real** — necessário replicar com outros mecanismos.

## Conclusão e Caminho Forward

A inspeção revelou que a "caixa preta" do acoplamento homeostático se decomõe da seguinte maneira:

1. **freud10d.rs**: 10D state governado por matriz de conectividade `w` de 10×10, com saída `omega` (DIM_OMEGA=3). Cada dimensão tem significado neutrosófico (T/I/F) independente.

2. **crossdomain_ingest.rs + structure.rs**: Projeção `q19` × `d15` → 15 blocos homólogos em 464D. O `mesh_z_464.json` e `block_norms` são estados globais aliasados temporalmente (14/27 pares consecutivos aliasados).

3. **homeostatic_coupling.py**: `discharge_turn` registra eventos no SQLite; `update_mesh_anchor` projeta bandas de camada em arestas do grafo 464D com mapeamento topográfico (early→Ferenczi+Groddeck+NasioPain, mid→Klein+Winnicott+NasioRev, late→Freud+Dolto+Lacan).

**As três propostas implementáveis**:

1. **Trace attribution em Rust** (`Freud10DTrace`, `project_to_mesh_464` com trace) — torna o "invisível" visível, registrando exatamente quais dimensões/sinais movem cada bloco por turno.

2. **3 mecanismos sutis de acoplamento**: (a) modulação `logit_bias`/temperatura por banda, (b) injeção `t0_prefill_gate`, (c) feedback neutrosófico no thinking — todos não destrutivos, auditáveis, com parâmetros de ganho controláveis.

3. **Protocolo A/B** com 5 métricas exatas — `delta_mesh_loss` (deixar de ser constante), `delta_eff_rank` correlação, `block_norms` Δ por bloco, `thinking_degenerate_loop` frequency, `mesh_blocks` aliasing rate.

**Critério de aceite**: 4 das 5 métricas exatasmust show diferenças significativas entre grupos A (atuivo) e B (clampado), com p < 0,05 corrigido, e `delta_mesh_loss` deixar de ser a constante 0,1736 no grupo A.

---
*Relatório gerado em 2026-12-21. Baseado na inspeção de: freud10d.rs, crossdomain_ingest.rs, structure.rs, mesh.rs, vector.rs, homeostatic_coupling.py, e os dois arquivos de auditagem em /tmp/omnimind/staging/. Nenhum arquivo em /content/omnimind-native/ foi modificado.*