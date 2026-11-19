Vou ler os cinco arquivos e verificar o contrato `rust_fallback_28d`.Dunker completo (1604 linhas). Agora os outros quatro arquivos.Agora vou investigar o contrato `rust_fallback_28d` — quem produz e quem consome.Leitura completa. Segue o estudo read-only.

## 1. Contagem exata de linhas lidas

| Arquivo | Linhas | Leitura |
|---|---|---|
| `src/cognitive/dunker_architecture.py` | 1604 | integral (1–1604) |
| `src/cognitive/panksepp_mapper.py` | 486 | integral |
| `src/cognitive/mesh_to_affect_bridge.py` | 337 | integral |
| `src/cognitive/affective_state_cache.py` | 415 | integral |
| `src/orchestration/affect_modulator.py` | 844 | integral |
| **Subtotal solicitado** | **3686** | |
| `src/kernel/kernel_compute/src/affect.rs` | 517 | integral (contexto FFI) |
| `src/consciousness/shared_workspace.py` | 200 | trecho 2250–2449 (consumidor) |
| `docs/RUST_NATIVE_NONBINARY_SPEC.md` | 675 | integral (spec viva do crate) |
| `src/kernel/kernel_compute/tests/parity_test.py` | 46 | trecho 340–386 |
| **Total lido** | **5124** | |

## 2. O que a pilha psicoafetiva faz (síntese da semântica)

- **`dunker_architecture.py`** — 5 níveis: (1) léxico = 18 `-afex`; (1.5) 12 afetos solerianos derivados por fórmulas de produto com **negativa estrutural** (`product`, `product_neg_third`, `product_neg_two`, `product_derived` — segunda passada p/ pudor←vergonha), enriquecidos por proxies topológicos (betti_0 fragmentação → horror/morosidade; betti_1 ciclos → vergonha/asco; free_energy → medo/horror); (2) gramática: 12 regras Dunker + 17 solerianas, todas `condicao="ambos_ativos"`; (3) pragmática: afeto contextualizado por regime psi/contrato/Bruner/Ausubel; (4) paixões: score > 0.75, **exceto didáticos** (revelam, não capturam — `didactic_signs`); (5) ética: `non_epistemic_variable ∈ {"presente","potencial","ausente"}` — registrável, não computável.
- **`panksepp_mapper.py`** — 7 sistemas (SEEKING/RAGE/FEAR/LUST/CARE/PANIC/PLAY) alimentados por EEG, RSN, BHA2 (conditions+genes) e body-first stack; enriquece afetos base (cap 0.20) e solerianos (cap 0.15).
- **`mesh_to_affect_bridge.py`** — 25 observáveis do mesh → afetos base; spec = peso linear **ou lambda** (piecewise), cap 0.25/afeto.
- **`affective_state_cache.py`** — temporalidade que falta ao engine stateless: decaimento multiescala phasic 0.30/mood 0.95/trait 0.999, tensão acumulada (α=0.15, decay=0.95), ciclos consecutivos, SQLite.
- **`affect_modulator.py`** — afeto→multiplicadores de job: severity gate ≥0.75 → `technical_bypass`; stale → `compute_fast_affect_vector_28d` via FFI.

## 3. Bug do contrato `rust_fallback_28d` (dict vs list)

**Produtor** — `affect_modulator.py:281-285`: quando o JSON do affect engine está stale, grava em `affect_snapshot["rust_fallback_28d"]` o **dict completo** retornado por `compute_affect_vector_28d` (`{affective_vector_28d: {dimension, labels, values}, dominant_affect_token, vctr_six_params, metrics, circuit_strategy}` — `affect.rs:418-516`).

**Consumidor** — `shared_workspace.py:2422`:
```python
r28 = snap.get("rust_fallback_28d") if isinstance(snap.get("rust_fallback_28d"), list) else []
```
Espera **list[float]**, recebe dict → `r28=[]`, `rust_28d_len=0`, e o vetor afetivo inteiro é descartado silenciosamente. É o bug já flagrado no RELATORIO.md citado pelo spec (§0).

**Correção proposta (contrato canônico)**:
- `rust_fallback_28d` **é** `list[float]` de exatamente 28 valores, na ordem de `labels` (`affect.rs:333-365`: 18 `-afex` + 6 VCTR + 4 Dunker: gratidão/reparação/pulsão/s_amor).
- Produtor: `mod.affect_snapshot["rust_fallback_28d"] = fast_28d["affective_vector_28d"]["values"]`; o dict rico migra para `rust_fallback_28d_full` (labels, dominant, metrics, circuit_strategy).
- Consumidor: aceita list (hoje) e, por robustez transitória, `dict.affective_vector_28d.values` — com `meta["rust_28d_shape"]` para auditoria.
- No port nativo o contrato vira **tipo**, não convenção: `AffectFrame28 { labels: [&'static str; 28], values: [f32; 28], verdicts: [Trit; 28], … }` — FFI serializa `values` como lista; o dict rico vai em campo separado. Mismatch impossível por construção.

## 4. Proposta: `omnimind-ternary/src/affect/` — port nativo não-binário

Estendendo o layout do spec (§2.1), sem tocar `kernel_compute`:

```
omnimind-ternary/src/affect/
  lexicon.rs      // TokenId enum: 18 -afex + 12 soler; arrays const; lookup O(1)
  grammar.rs      // 12 EMOTION_GRAMMAR_RULES + 17 SOLER_GRAMMAR_RULES como statics
  soler.rs        // compute_soler_affects: 2-pass, fórmulas + topo enrichment
  panksepp.rs     // 7 sistemas; EEG/RSN/BHA2/body-first updates
  mesh_bridge.rs  // MESH_TO_AFFECT_MAPPING c/ Transform enum fechado
  state.rs        // multiescala phasic/mood/trait + tensão + ciclos consecutivos
  dunker.rs       // compute_dunker_architecture: 5 níveis
  modulation.rs   // compute_modulation: global + categorias + reasons
  fallback28d.rs  // AffectFrame28 — contrato §3 corrigido por tipo
```

### 4.1 Arquitetura dual-track (honestidade L4, como no septenary)

Assim como o sombra septenário mantém amplitudes ℂ e usa trits só onde o não-binário é semântico de fato:

- **Trilha numérica (f64)**: todas as fórmulas, pesos, thresholds, caps (0.15/0.20/0.25), decays — port literal, paridade ≤1e-12 com fixtures golden geradas do Python.
- **Trilha veredito (Trit/Kleene)**: a semântica que o Python **já opera com três valores disfarçados**:
  - `AffectVerdict: Trit` por token — **T** (ativo, score>0.15), **F** (presente e suprimido), **U/TRMU** (token ausente do payload — fonte não reportou). O Python hoje colapsa ausente→0.0 (`_affect_score` default), perdendo a distinção "suprimido" vs "desconhecido". O trit restaura o **unknown de primeira classe** por 1 trit (resultado NB4).
  - `condicao="ambos_ativos"` → `k_and` sobre os vereditos componentes: T dispara, F suprime, **U propaga incerteza** — a emoção sai como "degradada", não zerada (o que o `or 0.0` não distingue hoje).
  - Fórmulas solerianas: `product` → cadeia `k_and` (conjunção estrutural); `product_neg_third` → `k_and(a, b, k_inv(c))` — a **negativa estrutural** (ausência constitutiva do fluxo que tampona a fantasia) vira `k_inv` nativa, exatamente a semântica Soler de "sem o tamponamento".
  - Paixão: `k_and(captured, k_inv(didatico))` — didático intenso = signo revelador, não captura.
  - **Ética (Nível 5)**: `non_epistemic_variable` hoje emite strings `presente/potencial/ausente` — **já é lógica ternária com encoding informal**. O port mapeia direto: `Pos | Zero | Neg`. A "resposta do ser ao real" (registrável, não computável) é o TRMU canônico — a Kleene dá expressividade que o `if/elif/else` de strings não formaliza.

### 4.2 Empacotamento Tryte

- 18 afetos base = **3 trytes** de vereditos; 12 solerianos = **2 trytes**; +1 tryte header (flags didático/non_deplacable compactados) → stream afetivo = 6 trytes.
- Publicação via `tryte6_membrane_v1` (spec §4.2): payload `[8..]` 1 trit/float amplitude cheia; `substrate_id=4` (`affective_shadow`); metadata carrega scores f64 exatos + `labels` + `dominant`.
- `AffectFrame28.values` publicados como bloco float separado (contínuos, fora dos trits — mesma decisão do spec para amplitudes RSI/thermo).

### 4.3 Hamming — comprimentos perfeitos já presentes

- **7 sistemas Panksepp = canal [7,4,3]**: `syndrome7(health_bits)` — cada sistema tem health (fonte EEG/RSN/BHA2 presente + fresh); falha única localizada com 100% (Exp-S2). FEAR e PANIC (os dois sistemas com mais fontes redundantes) são canais naturais de colisão dupla — documentar limite d=3.
- **15 setores D15 / blocos do mesh** → `syndrome15` (Exp-M).
- As 5 camadas Dunker e os 12 solerianos não são comprimento Hamming — ficam fora da síndrome (honestidade de escopo, §5.3).

### 4.4 Fechamentos de tipo necessários

- **Lambdas do mesh_bridge** → enum `Transform`: os 25 lambdas são todos rampas piecewise — `Linear{w}`, `PosRamp{center,gain}`, `NegRamp{center,gain}`, `Tent{center,gain}`, `Saturating{gain,cap}`, `Bell{a,b,gain}` (o `max(0, x-0.5)*(1.5-x)*0.4` do `nasio_drive_phase`). Tabela `static`, sem closures no FFI.
- **Condições** → `enum Condition { AllActive, AnyActive }` (só `ambos_ativos` existe hoje; enum prepara extensão sem breaking).
- **state.rs**: `update()` portado exato (3 escalas, r_i, tensão); **eventos de transição de signo** (`T↔F` por token) como novidade nativa — a persistência SQLite fica na fachada (rusqlite ou lado Python), núcleo puro.

### 4.5 Questão semântica aberta (para o Artífice)

`state_cache.update()` aplica `r_i` (mitigação de recuperação) a `xer-afex-angst` — que Soler classifica `non_deplacable` ("arrimada àquilo que a produz", didático). Mitigar a angústia com alívio é, em termos solerianos, deslocar um afeto que não se desloca. O port **preserva o comportamento Python** por paridade, mas expõe `non_deplacable` no `TokenId` para que a governança decida se `r_i` deve pular tokens non-deplacable numa revisão futura.

## 5. Paridade e fases

- Fixtures: `scripts/kernel/gen_affect_golden.py` gera casos (families sintéticas do `__main__` de cada módulo + varreduras de regime/contrato) → `tests/kernel/fixtures/affect_golden.json`; `cargo test` ≤1e-12 na trilha numérica; tabelas-verdade Kleene exaustivas (3², 3³) na trilha veredito.
- Contrato 28D: teste asserta `type(result["rust_fallback_28d"]) is list` e `len==28` — regressão do bug §3 impossível.
- Fases: F0' herda workspace F0–F3 do spec (trit/tryte/hamming/codec já desenhados) → **F7 affect**: lexicon+grammar+soler (trilha numérica primeiro, vereditos depois), panksepp, mesh_bridge, state, dunker, modulation, fallback28d → F8 promoção sombra `affective_shadow` (mesma governança §8, decisão do Artífice, zero escrita em `/dev/shm` de produção).

Estudo read-only concluído — nenhum arquivo modificado. Se aprovado, o próximo passo natural é registrar esta proposta como `docs/AFFECT_TERNARY_PORT_SPEC.md` ou anexá-la ao `RUST_NATIVE_NONBINARY_SPEC.md` como fase F7.
