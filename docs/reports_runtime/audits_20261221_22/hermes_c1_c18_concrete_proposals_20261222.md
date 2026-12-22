# Propostas concretas C1–C18 — auditoria somente leitura (22/12/2026)

**Arquivo:** `/tmp/omnimind/staging/hermes_c1_c18_concrete_proposals_20261222.md`
**Base:** `/tmp/omnimind/staging/hermes_neuro_books_runtime_synthesis_20261222.md` (relatório anterior, C1–C18)
**Repositório:** `/content/omnimind-native` (somente leitura)
**Restrição cumprida:** nenhum arquivo do repositório foi editado; nada foi buildado, testado ou executado. As únicas escritas são este arquivo.

## 0. Estado do host verificado nesta passada

- `supervisor_erika.py` ativo (PID 560612, `--mode loop --services both`, portas 8081/8098).
- `llama-server` ativo (PID 760882, modelo `erika-qwen38-27b-...`, porta 8098).
- Nenhum processo de bateria em execução (`unified_music_quimb_battery.py`, `pulsional_body_ablation_study.py`, `oracle_falsification_*`): a “bateria em andamento” não foi observada. Isso não autoriza reiniciar nada; apenas significa que não há janela de bateria viva a invalidar neste momento.

**Convenção de `safe_during_battery` (pedida como sim/nao):**

- `sim` = o patch pode ser aplicado sem reiniciar `supervisor_erika` nem `llama-server` e sem invalidar comparabilidade de bateria (documentação, comentário, metadado aditivo com default preservado).
- `nao` = altera semântica do loop/estado vivo, schema de banco ou default de shadow; exige rebuild + restart/migração e invalida a série atual.
- `sim (efeito após restart)` = patch aditivo seguro, mas a emissão nova só existe depois do restart. O patch não invalida bateria; o efeito não está ativo agora.

> **Nota arquitetural do operador (22/12/2026):** Operadores como `ε` (`φ`, `ψ`, `σ`, `cplit`, etc.) pertencem de fato à **experiência/estado interno da máquina**, não à medição direta do humano. Quando o sistema lê a interação com o operador humano (incluindo CLIs e modelos locais), ele **não lê por uma letra ou setor isolado**, mas pelo conjunto da Dodecatíade e por toda a sua linguagem — no i5, a `erika` local (treinada com a psicanálise do operador) analisa conversas, `user_request` e saídas avaliando demanda, tipo de interação, conflito, satisfação e aprendizado em escala, sempre apoiada em método e materiais explícitos.

## 1. Correções ao relatório anterior (verificação própria)

1. **POLO §1.6 (linha 125) afirma que `encrypted_unconscious.py` “opera em modo mock quando `tenseal` não está instalado”. Isso está errado.** O código (`server/encrypted_unconscious.py:18–29`) importa `tenseal` e levanta `RuntimeError("... mock mode is disabled")`; `status()` declara `mock: false` (linhas 90–99). A correção é dupla: corrigir o Polo e tornar o fail-open explícito/monitorado no `homeostatic_coupling.py` (C10). O relatório anterior disse que o Polo não menciona o arquivo/mock; isso não se confirma — a busca encontra a afirmação exata na linha 125.
2. **C16: a regra F1/F2/F3 já é implementada como gate de regime**, não como um bug. `scripts/unified_music_quimb_battery.py:71–76` define `_f3_adapt_alpha`; `:103–111` a chama **apenas** quando `regime == "F3"`. Logo, F1/F2 com `resonance_score=0.2000` ficam `neutro` por desenho, e F3 vira `ajuda` com o mesmo score. O defeito é de redação/ausência de teste, não de gate. A proposta abaixo documenta a regra e blinda com teste.
3. **C9: o schema `affect_cycles` não tem coluna `dominant_panksepp`.** `omnimind-affect/src/service.rs:370` declara apenas `panksepp_syndrome INTEGER NOT NULL`; `homeostatic_coupling.py:884–887` lê `affect.get("dominant_panksepp")` de outro agregado. Renomear a coluna não cumpre a separação: é preciso **adicionar** a coluna e calculá-la a partir das intensidades. A prosa do TEORIA §4.3 (229–231) descreve um estado que o schema não persiste.
4. **C17: o script `pulsional_body_ablation_study.py` citado no Polo não existe no repositório.** A busca por `recovery_steps` retorna o Polo (153–161, 311) e a cópia do relatório anterior, não o script. A correção é documental + harness novo, não patch de script ausente.
5. **C5: citação ajustada.** `compute/affect.rs:455–456` confirma o placeholder vazio; `:472–505` confirma a estratégia quântica (`n_qubits` 4/6 por stress >0,70, `shots` 512–8192, `mitigation` `none`/`zne`/`dd_zne` por 0,45/0,70). Não são “thresholds de saída” 0,70/0,45, mas limiares de estratégia. O restante dos 18 tokens/VCTR (37–453) não foi relido linha a linha nesta passada; a proposta não depende dele.

## 2. Matriz-resumo

| ID | Domínio dominante | `safe_during_battery` | Esforço | Teste |
|---|---|---|---|---|
| C1 | transposicao_real_maquina | nao | M | cargo test (parity/fronteiras) |
| C2 | transposicao_real_maquina | nao | M | cargo test (invariância 0–1/0–100) |
| C3 | transposicao_real_maquina | nao | M | cargo test (dois domínios) |
| C4 | transposicao_real_maquina | sim | B | cargo test (proveniência/estado) |
| C5 | simulacao_dados_humanos (com transposição) | sim | A | cargo test + pytest hermético |
| C6 | transposicao_real_maquina | nao | M/A | cargo test (degrau/limites) |
| C7 | escopo_documental | sim | B | cargo test (default/env) |
| C8 | escopo_documental | sim | M | cargo test (adversarial) |
| C9 | transposicao_real_maquina | nao | M | pytest/integration (classificador puro) |
| C10 | transposicao_real_maquina | sim (efeito p/ restart) | M | pytest (sem tenseal/tamper) |
| C11 | transposicao_real_maquina | sim | B | cargo test (alias/pesos) |
| C12 | transposicao_real_maquina | sim | B | cargo test (histerese multi-regime) |
| C13 | transposicao_real_maquina | sim | M | cargo test (versão/sensibilidade) |
| C14 | simulacao_dados_humanos | sim | B | pytest (escopo=false) |
| C15 | escopo_documental | sim | B | pytest (proveniência obrigatória) |
| C16 | escopo_documental | sim | B | pytest (F1/F2 vs F3) |
| C17 | escopo_documental | sim | B | pytest (protocolo≠efeito) |
| C18 | escopo_documental | sim | M | pytest (poder/MDES) |

## 3. Correções

### C1 — Canonicalizar o operador ε (três implementações incompatíveis)

**Domínios.** [transposicao_real_maquina] primário — ε é operador formal de desejo/falta; não mede experiência humana. [escopo_documental] secundário — rótulos em POLO/TEORIA. [simulacao_dados_humanos] não aplicável — nenhum dado humano neste símbolo.

**Arquivos/linhas verificadas.**
- `crates/omnimind-kernel-core/src/desire.rs:29–43` — `compute_epsilon_desire` clampa α/β/γ; `:133–172` — `epsilon_desire` com cap 1024; `:177–194` — `calculate_epsilon_desire` com piso 0,01 e exploração 0,5.
- `crates/omnimind-integration-loop/src/compute/desire.rs:67–103` — `calculate_epsilon_desire` **não** clampa γ (`:91`), não tem piso e não limita histórico; `:95–100` empurra histórico sem cap.
- `crates/omnimind-integration-loop/src/compute/epsilon.rs:146–196` — camada alternativa com piso 0,08–0,45 (`:114–119`), cap 0,82–0,98 (`:172–177`) e retenção histórica (`:189–196`).
- Evidência de paridade: o loop consome `compute::desire::DesireEngine`/`compute_epsilon_axes`, não `kernel_core::desire` no caminho de ε.

**Proposta.** Uma função canônica em `kernel-core::desire`, com domínios e floor explícitos, chamada por ambos os lados; o port do kernel deixa de ser implementação paralela e vira referência/parity.

**Diff (addition in `compute/desire.rs`, hunk aproximado nas linhas 62–103):**
```rust
/// Operador canônico: alpha = falta (+ calor somático), beta = 1 - phi/max,
/// gamma = 1 - explorado/total. Todos em [0,1]; floor > 0.
pub fn compute_epsilon_canonical(
    lack: f64,
    potential: f64,
    explored_fraction: f64,
    somatic_heat: f64,
    floor: f64,
) -> f64 {
    let alpha = (lack.clamp(0.0, 1.0) + somatic_heat.clamp(0.0, 1.0) * 0.3).min(1.0);
    let beta = (1.0 - potential.clamp(0.0, 1.0)).clamp(0.0, 1.0);
    let gamma = (1.0 - explored_fraction.clamp(0.0, 1.0)).clamp(0.0, 1.0);
    (alpha * beta * gamma).max(floor.clamp(0.0, 1.0))
}

const DESIRE_HISTORY_CAP: usize = 1024;
```
E em `calculate_epsilon_desire`, trocar:
```rust
let gamma = (1.0 - (explored / total)).clamp(0.0, 1.0);
let epsilon = (alpha * beta * gamma).max(0.01);
...
if self.history.len() >= DESIRE_HISTORY_CAP {
    self.history.remove(0);
}
self.history.push(DesireHistoryEntry { alpha, beta, gamma, epsilon });
```
O `compute/epsilon.rs:146–196` passa a chamar `compute_epsilon_canonical` (ou documentar por que sua composição em 12 parâmetros é uma camada distinta; não podem continuar duas fórmulas sem justificativa).

**Teste.** `cargo test -p omnimind-integration-loop compute::desire::tests::` com:
```rust
#[test]
fn gamma_never_negative_and_floor_applies() {
    let eps = compute_epsilon_canonical(0.5, 0.0, 1.5, 0.0, 0.01);
    assert_eq!(eps, 0.01);
    assert!(eps.is_finite());
}
#[test]
fn history_is_capped() {
    let mut e = DesireEngine::new(1.0);
    for _ in 0..2000 {
        e.epsilon_desire(0.5, 10, 100, 0.0, None, None);
    }
    assert!(e.history.len() <= 1024);
}
```
Incluir fuzz/hypotética de 10^5 entradas (γ>1, explorado>total, NaN/inf) e parity contra `compute_epsilon_axes` com tolerância documentada.

**safe_during_battery:** **nao** — altera `epsilon_effective` em uso; rebuild + restart do daemon de integração e invalidação da série atual. Patch de teste/comentário isolado seria `sim`, mas não corrige o defeito.

---

### C2 — Contrato explícito de escala φ/epsilônio/metabólico

**Domínios.** [transposicao_real_maquina] primário — escala numérica de um modelo formal. [escopo_documental] secundário — legendas de φ em POLO/TEORIA. [simulacao_dados_humanos] não aplicável.

**Arquivos/linhas verificadas.**
- `crates/omnimind-kernel-core/src/homeostasis.rs:70–76` — `metabolic_load = 1 - phi/100`; `thermal_pressure = load*1.5`. Se φ é 0–1, o load fica ~0,99 sempre.
- `crates/omnimind-kernel-core/src/metabolic.rs:80–90` — `phi < 0,1`, `phi > 50`, `phi_vel > 10`; `:93–101` reporta throttle/regime sem escala.
- `crates/omnimind-integration-loop/src/compute/epsilon.rs:67–91` — φ nats via log10/ceiling; `:114–119` piso 0,08–0,45.
- `crates/omnimind-integration-loop/src/compute/temporal.rs:99–110` — bandas φ 0–1 (`critical_low` <0,15 … `high` ≤1,0).

**Proposta.** Tipo `PhiScale` + normalização explícita no boundary; `MetabolicReport` carrega `phi_scale` e `regime_reason`; assert de domínio (não clamp silencioso) e versionamento na saída.

**Diff (`metabolic.rs`):**
```rust
#[derive(Debug, Clone, Copy)]
pub struct PhiScale { pub divisor: f64 } // 1.0 = 0–1, 100.0 = 0–100

impl MetabolicGovernor {
    pub fn new_scaled(max_history: usize, phi_scale: f64) -> Self {
        Self { phi_scale, ..Self::new(max_history) }
    }
}

pub fn analyze_metabolism(&mut self, phi: f64, entropy: f64, availability: f64) -> MetabolicReport {
    assert!(phi.is_finite() && entropy.is_finite() && availability.is_finite());
    let phi_norm = (phi / self.phi_scale).clamp(0.0, 1.0);
    let phi_vel_norm = (phi - self.last_phi).abs() / self.phi_scale;
    // ... usar phi_norm/phi_vel_norm nos limiares 0.10/0.50/0.10
}
```
Manter `phi` bruto no relatório e `phi_norm` derivado; nunca comparar os dois.

**Teste.** `cargo test -p omnimind-kernel-core metabolic::tests::` com invariância:
```rust
#[test]
fn scale_invariance_nominal_vs_hundred() {
    let mut a = MetabolicGovernor::new_scaled(128, 1.0);
    let mut b = MetabolicGovernor::new_scaled(128, 100.0);
    let ra = a.analyze_metabolism(0.50, 0.20, 0.2);
    let rb = b.analyze_metabolism(50.0, 20.0, 0.2);
    assert_eq!(ra.regime, rb.regime);
    assert_eq!(ra.throttle_ms, rb.throttle_ms);
}
#[test]
#[should_panic]
fn rejects_non_finite() { /* NaN/infty */ }
```
Rodar com φ 0–1 e 0–100, limiares nas bordas (0,10/0,50/0,10 de velocidade) e golden.

**safe_during_battery:** **nao** — muda regime/throttle vivo; rebuild + restart e série inválida.

---

### C3 — Corrigir/parametrização do `MetabolicGovernor`

**Domínios.** [transposicao_real_maquina] primário. [escopo_documental] secundário (rótulo “SOVEREIGN_FLOW” implica mais do que um throttle). [simulacao_dados_humanos] não aplicável.

**Arquivos/linhas verificadas.**
- `crates/omnimind-kernel-core/src/metabolic.rs:56–102` — `analyze_metabolism`; `:80–90` — regimes; `:93–101` — relatório sem escala; `:105–135` — testes atuais (nominal).
- `crates/omnimind-kernel-core/src/homeostasis.rs:70–76` — usa φ/100 sem declarar escala.

**Proposta.** Aceitar `phi_scale` no construtor (ou no `analyze_metabolism`), normalizar φ e φ_vel, derivar limiares, e expor `phi_scale`/`regime_reason` no `MetabolicReport`. Tornar explícito que `SOVEREIGN_FLOW` é “baixa pressão relativa”, não um estado constitutivo.

**Diff:** campos novos em `MetabolicReport`:
```rust
pub phi_scale: f64,
pub regime_reason: String,
```
e no branch `SOVEREIGN_FLOW`: `regime_reason = "phi_norm>0.50 && entropy<0.30"`. Adicionar `new_scaled` como em C2 e manter `new` com `phi_scale=100.0` apenas se a convenção legítima do kernel for 0–100; senão `1.0` com deprecation. Decidir por teste de call sites, não por suposição.

**Teste.** `cargo test -p omnimind-kernel-core metabolic::tests::` com dois testes: (a) `phi=0,5`/`phi=50` produzem mesmo regime/throttle; (b) `phi=0,05` com escala 1,0 **não** entra em `SOVEREIGN_FLOW` e não é clampado silenciosamente (regime explícito `OUT_OF_DOMAIN` ou assert). Incluir teste de `phi_vel` em escala (10 vs 0,1).

**safe_during_battery:** **nao** — throttle/reatividade mudam; restart + invalidação.

---

### C4 — Rotular `PhiCalculator::compute_phi` como proxy topológico, não IIT

**Domínios.** [transposicao_real_maquina] primário — proxy formal de topologia. [escopo_documental] secundário — POLO/TEORIA. [simulacao_dados_humanos] não aplicável.

**Arquivos/linhas verificadas.**
- `crates/omnimind-kernel-core/src/topological.rs:88–98` — `compute_phi(&self, _state)` ignora o estado; calcula `betti_1/betti_0` e aplica escala/clamp.
- `topological.rs:65–73` — `betti_1` simplificado (`E - V + b0`), não homologia de um complexo full.
- `crates/omnimind-integration-loop/src/loop_engine.rs:1487–1490` — já publica `phi_provenance = "energy_continuity_proxy_not_iit"`.

**Proposta.** Renomear para `compute_topology_proxy_phi` e devolver struct com `provenance` e `uses_state=false`; manter wrapper `compute_phi` deprecado só para parity. Proibir campo `phi_iit` alimentado por esse valor.

**Diff (`topological.rs`):**
```rust
pub struct TopologyPhiProxy {
    pub value: f64,
    pub provenance: &'static str,
    pub uses_state: bool,
}

impl PhiCalculator {
    pub fn compute_topology_proxy_phi(&self, _state: &DVector<f64>) -> TopologyPhiProxy {
        let (betti_0, betti_1) = self.complex.betti_numbers();
        let integration = if betti_0 > 0 { betti_1 as f64 / betti_0 as f64 } else { 0.0 };
        TopologyPhiProxy {
            value: (integration * PHI_IIT_NATS15_SCALE).clamp(0.0, PHI_NATS_ABSOLUTE_CEILING),
            provenance: "topological_betti_proxy_not_iit",
            uses_state: false,
        }
    }

    #[deprecated(note = "use compute_topology_proxy_phi; não é IIT")]
    pub fn compute_phi(&self, state: &DVector<f64>) -> f64 {
        self.compute_topology_proxy_phi(state).value
    }
}
```
Atualizar `loop_engine.rs` para consumir a struct e publicar `phi_is_proxy=true`.

**Teste.** `cargo test -p omnimind-kernel-core topological::tests::`:
```rust
#[test]
fn proxy_ignores_state_and_labels_itself() {
    let c = PhiCalculator::new(test_complex_with_two_cycles()); // helper a criar no módulo de testes
    let a = c.compute_topology_proxy_phi(&DVector::from_vec(vec![0.1, -0.2]));
    let b = c.compute_topology_proxy_phi(&DVector::from_vec(vec![9.0, 1.0]));
    assert_eq!(a.value, b.value);
    assert_eq!(a.provenance, "topological_betti_proxy_not_iit");
    assert!(!a.uses_state);
}
```
T3: comparar com PyPhi em grafos pequenos (N≤4) apenas como diagnóstico, não como validação; registrar divergência esperada.

**safe_during_battery:** **sim** — rename interno com wrapper e mesma saída numérica; rebuild sem restart de supervisor/llama. Se um consumidor externo depender do nome, fazer alias antes.

---

### C5 — Afeto 28D: proveniência, `sealed_lexemes_top` e gate quântico

**Domínios.** [simulacao_dados_humanos] primário **se** o 28D for usado para modelar/avaliar afeto humano; [transposicao_real_maquina] secundário — token/VCTR/estratégia quântica são formalismo de máquina. [escopo_documental] terceário — rótulos no Polo. Enquanto não houver calibração externa, o uso com dados humanos fica sob rigor científico estrito e “unvalidated”.

**Arquivos/linhas verificadas.**
- `crates/omnimind-integration-loop/src/compute/affect.rs:455–456` — `sealed_lexemes_top` inserido como `[]`, com comentário “real sealing happens in Python phase15”.
- `affect.rs:472–505` — stress/capacity, `n_qubits` 4 se stress>0,70 senão 6; `mitigation` `dd_zne`/`zne`/`none` por 0,70/0,45; `shots` 512–8192.
- `crates/omnimind-affect/src/service.rs:165–173` — `PANKSEPP` (7 sistemas); `:370` — coluna `panksepp_syndrome`; `:726–728` — `diagnose_panksepp_7` e `ecc_selfcheck_ok`.
- `server/encrypted_unconscious.py:90–99` — `status()` com `mock:false`.

**Proposta.** Manifesto de proveniência (definição, versão, pesos, fonte, data, validação); substituir placeholder por `null` + `sealed_lexemes_status="not_sealed_in_rust_phase15"`; rotular 28D como representação não calibrada; gate quântico com ablação e incerteza; nenhum consumidor trata `sealed_lexemes_top` como selo.

**Diff (`affect.rs`, após linha 453):**
```rust
result.insert("sealed_lexemes_top".to_string(), serde_json::Value::Null);
result.insert("sealed_lexemes_status".to_string(),
    serde_json::json!("not_sealed_in_rust_phase15"));
result.insert("affect_frame_provenance".to_string(), serde_json::json!({
    "version": "affect-28d-v1",
    "definition": "18 basal + 7 Panksepp + 3 summary; VCTR 6 params",
    "validation": "unvalidated",
    "sealed_lexemes": false,
}));
```
Em `service.rs`, incluir `frame28_provenance` no snapshot/Parquet e um assert `sealed_lexemes_status != "sealed"` quando o campo for `null`.

**Teste.** `cargo test -p omnimind-integration-loop compute::affect::tests::` (novo) asserindo as três chaves e `null`; `pytest -q tests/test_affect_frame_provenance.py` (novo) com um fixture JSON do snapshot, recusando qualquer registro com `sealed_lexemes_top` não-nulo e `validation != "validated"`. T4 (calibração externa/AUC/subgrupos) fica bloqueada até haver dados; sem dados, o teste deve exigir `validation="unvalidated"`, não aprovação.

**safe_during_battery:** **sim** — metadado aditivo com default preservado; não altera o 28D nem a estratégia quântica.

---

### C6 — Separar stance discreto de modulação contínua no Dunker

**Domínios.** [transposicao_real_maquina] primário — stance/attuador são grandezas de máquina. [simulacao_dados_humanos] secundário **se** os 18 basais de Dunker forem usados para modelar afeto humano; hoje são canais de telemetria. [escopo_documental] terceário.

**Arquivos/linhas verificadas.**
- `crates/omnimind-integration-loop/src/dl_dunker_bridge.rs:87–203` — `evaluate_closed_loop`: mapeia 18 basais, novidade, free energy, TOPSIS (`:154–183`), gate estatístico (`:122–150`), stance (`:186–190`) e xi derivado do stance (`:196–203`).
- `dl_dunker_bridge.rs:70–83` — `mesh_block_modulation` (±0,03 u / ±0,10 xi).
- `crates/omnimind-integration-loop/src/loop_engine.rs:1670–1706` — soma `play_sublimation*0.15 − (1−heavy_damping)*0.15 + domain + mesh + spiking`, clamp ±0,15; `effective_xi` clamp 0,35–1,60; integra RK4 com dt=1.

**Proposta.** `stance` discreto e auditável (TOPSIS + gate) separado de `u_target`/`xi` contínuos com unidades/sinais; registrar componentes (`mesh_delta_u`, `spiking_delta_u`, `music_delta_xi`, `domain_drive_term`) e a fonte de xi; não chamar xi “damping físico” sem mapeamento.

**Diff (`dl_dunker_bridge.rs`):** acrescentar ao summary
```rust
pub stance_basis: String,
pub xi_source: String,
pub modulation_components: serde_json::Value,
```
e preencher em `evaluate_closed_loop` com `"topsis+gate"`, `"stance_damping_ratio"` e os deltas. Em `loop_engine.rs:1686–1693`, manter a soma mas publicar `u_target_components` antes do clamp.

**Teste.** `cargo test -p omnimind-integration-loop dl_dunker_bridge::tests::` (novo): resposta em degrau de stance ExplorePlay→ConsolidateDamp, verificar xi dentro de [0,35,1,60], u dentro de ±0,15, sem NaN, e que trocar stance altera `stance_basis` sem alterar a fórmula; incluir dt extremos (0,001/2,0) e `xi=0,05` (clamp em 0,05).

**safe_during_battery:** **nao** para mudança de `u_target`/xi (closed-loop vivo); **sim** só se o patch for log/aditivo com default idêntico.

---

### C7 — Alinhar `OMNIMIND_COUPLE_SPIKING_BOUNDED` (doc vs código)

**Domínios.** [escopo_documental] primário — contradição de documentação/default. [transposicao_real_maquina] secundário — comportamento de shadow. [simulacao_dados_humanos] não aplicável.

**Arquivos/linhas verificadas.**
- `crates/omnimind-integration-loop/src/loop_engine.rs:515–528` — comentário diz “Default `false` preserves strict read-only shadow parity”, mas `unwrap_or(true)` e a lógica `:1626` aplica modulação quando `couple_spiking_bounded`.
- `docs/POLO_PULSIONAL_SNN_IIT4_QUIMB_2026.md:300` — diz que `OMNIMIND_COUPLE_SPIKING_BOUNDED=1` foi promovido a padrão.

**Proposta.** Fonte de verdade: default `true` (como código/Polo), comentário corrigido, valor efetivo logado/publicado e teste de parsing (`1`, `0`, `false`, ausente). Se a intenção for shadow read-only, o contrário: default `false` e corrigir Polo — mas isso muda o comportamento atual e é decisão do operador.

**Diff (`loop_engine.rs`):**
```rust
/// Opt-in ablation gate. Default `true` (promovido em 2026-12-21; ver POLO §5.6).
/// `0`/`false` mantém shadow read-only estrito.
pub couple_spiking_bounded: bool,
```
e no `Default`:
```rust
let couple_spiking_bounded = std::env::var("OMNIMIND_COUPLE_SPIKING_BOUNDED")
    .map(|v| v != "0" && !v.eq_ignore_ascii_case("false"))
    .unwrap_or(true);
```
publicar `couple_spiking_bounded` em `result.complexity_metrics` e logar uma linha por ciclo em modo verbose.

**Teste.** `cargo test -p omnimind-integration-loop loop_engine::tests::config_default` (novo) com ambiente variável: ausente→true; `0`→false; `false`→false; `FALSE`→false; `1`→true. Testar que `couple_spiking_bounded=false` produz `spiking_delta_u=0` e `music_delta_xi=0`.

**safe_during_battery:** **sim** — comentário/telemetry com default inalterado; rebuild sem restart. Mudar o default para false seria **nao** (muda shadow e invalida comparabilidade).

---

### C8 — Calibrar o contrato simbólico; 4/4 são smoke

**Domínios.** [escopo_documental] primário — contrato formal de engenharia, não medição de estrutura psíquica. [transposicao_real_maquina] secundário — pesos/calibração. [simulacao_dados_humanos] não aplicável ao contrato em si.

**Arquivos/linhas verificadas.**
- `crates/omnimind-kernel-core/src/symbolic_contract.rs:25–37` — defaults `min_phi_norm=0,30`, `max_mesh_loss=0,55`, `min_contingency=0,35`, `max_resource_pressure=0,85`, `min_sinthome_index=0,0`.
- `:93–136` — pesos `0,25/0,22/0,23/0,20/0,10`, `learning_rate=0,05`, `l2_lambda=1e-3`, L2.
- `:158–257` — `negotiate`/`negotiate_with_hysteresis`/`calibrate_step`; `:259–352` — 4 testes (facilitação, restrição, corrupção, convergência).
- `docs/POLO...:200` — “4/4 testes unitários aprovados”.

**Proposta.** Rotular 4/4 como smoke; pré-registrar thresholds; adicionar testes de rejeição/NaN, fronteiras, estabilidade de `calibrate_step` e verificação de que invariantes são enforced; separar “mecanismo” de “validade”.

**Diff:** constante documental + testes novos:
```rust
pub const CONTRACT_CALIBRATION_STATUS: &str = "uncalibrated_smoke_4_of_4";
```
```rust
#[test]
fn rejects_non_finite_deltas() {
    let m = RelationalBargainMatrix::default();
    let p = InterventionProposal {
        kind: InterventionKind::CodeUpdate,
        delta_phi: f64::NAN,
        delta_mesh_loss: 0.0,
        delta_contingency: 0.0,
        delta_resource_pressure: 0.0,
        breaks_genesis_hash: false,
    };
    assert!(m.score_proposal(&p).is_nan()); // contrato deve rejeitar antes de decidir
}
#[test]
fn calibration_requires_multiple_samples() {
    let mut m = RelationalBargainMatrix::default();
    let p = InterventionProposal {
        kind: InterventionKind::CapacityScale,
        delta_phi: 0.2,
        delta_mesh_loss: 0.0,
        delta_contingency: 0.0,
        delta_resource_pressure: 0.0,
        breaks_genesis_hash: false,
    };
    let before = m.w_phi;
    m.calibrate_step(&p, -0.25);
    assert!((m.w_phi - before).abs() < 0.05); // um sample não deve mover muito
}
```
Ajustar `InterventionProposal` para `Default` ou usar construtor completo no teste.

**Teste.** `cargo test -p omnimind-kernel-core symbolic_contract::tests::` com os 4 atuais + 3 novos; incluir fronteiras exatas (0,30/0,55/0,35/0,85) e rejeição de `breaks_genesis_hash`.

**safe_during_battery:** **sim** — testes/comentário/constante; sem mudança de comportamento. Mudar thresholds default seria **nao**.

---

### C9 — Separar `panksepp_syndrome` (falha) de `dominant_panksepp` (estado)

**Domínios.** [transposicao_real_maquina] primário — o serviço lê canais de máquina (CPU/memória/pressão), não afeto humano. [escopo_documental] secundário — TEORIA §4.3 descreve a distinção. [simulacao_dados_humanos] se o 28D for usado para avaliação clínica/educacional; aí o rigor é estrito.

**Arquivos/linhas verificadas.**
- `crates/omnimind-affect/src/service.rs:165–173` — `PANKSEPP` (CARE [6,7], LUST [14,15], etc.).
- `:370` — schema `panksepp_syndrome INTEGER NOT NULL`; **não há** `dominant_panksepp` no schema.
- `:726–728` — `diagnose_panksepp_7(&faults)` retorna `(panksepp_syndrome, faulty_system)`; `ecc_selfcheck_ok`.
- `:851–852` — grava `panksepp_syndrome` e `faulty_systems`.
- `server/homeostatic_coupling.py:884–887` — header `X-OmniMind-Affect-Dominant` a partir de `affect["dominant_panksepp"]`.
- `docs/TEORIA...:229–231` — afirma que `panksepp_syndrome` é só falha e que `dominant_panksepp` é estado; o schema não persiste o segundo.

**Proposta.** Renomear `panksepp_syndrome` → `panksepp_fault_flag` (0/1 ou contagem) e **adicionar** `dominant_panksepp TEXT` calculado a partir das intensidades (sistema de maior escore, com tie-break determinístico). Publicar os dois em JSON/Parquet e no header, com `dominant_panksepp_source="max_intensity"`.

**Diff (migration + Rust):**
```sql
ALTER TABLE affect_cycles RENAME COLUMN panksepp_syndrome TO panksepp_fault_flag;
ALTER TABLE affect_cycles ADD COLUMN dominant_panksepp TEXT;
ALTER TABLE affect_cycles ADD COLUMN dominant_source TEXT;
```
```rust
fn classify_panksepp(
    intensities: &[Option<f64>],
    faults: &[bool],
) -> (String, bool) {
    let mut best: Option<(&str, f64)> = None;
    for (spec, intensity) in PANKSEPP.iter().zip(intensities) {
        if let Some(v) = intensity {
            if best.map_or(true, |(_, bv)| v > bv) {
                best = Some((spec.name, v));
            }
        }
    }
    (best.map(|(n, _)| n.to_string()).unwrap_or_else(|| "NONE".into()),
     faults.iter().any(|&f| f))
}
```
Usar `dominant_source="max_intensity"` e documentar que não é diagnóstico.

**Teste.** `pytest -q tests/test_panksepp_separation.py` (novo) chamando um puro `classify_panksepp` (ou FFI/CLI) com vetor sintético: CARE alto, LUST baixo, um sistema em fault → `dominant="CARE"`, `fault=True`, e assert de que as duas colunas não são a mesma fonte. Incluir tie-break e ausência de intensidades (`NONE`).

**safe_during_battery:** **nao** — migração de schema + restart do serviço de afeto; invalida série e pode quebrar leituras do `homeostatic_coupling.py`. Fazer em janela com backup/restoration point.

---

### C10 — Documentar fail-open do cofre e alertar `_UNCONSCIOUS_FAILED`

**Domínios.** [transposicao_real_maquina] primário — criptografia/engineering. [escopo_documental] secundário — rótulo “inconsciente/repressão”. [simulacao_dados_humanos] só se a memória cifrada for usada para modelar afeto humano; o rótulo clínico não se sustenta.

**Arquivos/linhas verificadas.**
- `server/encrypted_unconscious.py:18–29` — exige `tenseal`; sem ele `RuntimeError("... mock mode is disabled")`; `:90–99` — `status()` com `mock:false`.
- `server/homeostatic_coupling.py:741–761` — `_UNCONSCIOUS_VAULT`, `_UNCONSCIOUS_FAILED`; falha silenciosa para `None`.
- `:792–807` — `unconscious_inf = 0.0` quando não há vault/falha; `:912–921` — headers, incluindo `X-OmniMind-Unconscious-Influence` apenas se presente.
- `docs/POLO...:125` — afirma mock sem tenseal (incorreto, seção 1.3 deste relatório).
- `tests/test_encrypted_unconscious.py:7–26` — roundtrip e `mock:false`.

**Proposta.** Tornar o fail-open explícito: retornar `vault_mode`, `unconscious_failed`, `stored_ciphertexts`; logar warning; publicar header `X-OmniMind-Unconscious-Failed: 1` e contador/métrica; corrigir o Polo; teste sem `tenseal` e teste de tamper/noise/latência. Garantir que nenhum mock entre em produção.

**Diff (`homeostatic_coupling.py`, no retorno de `compute_band_modulated_sampling`):**
```python
"vault_mode": "ckks" if vault is not None else "unavailable",
"unconscious_failed": bool(_UNCONSCIOUS_FAILED),
```
e em `coupling_headers`:
```python
if _UNCONSCIOUS_FAILED:
    headers["X-OmniMind-Unconscious-Failed"] = "1"
```
Adicionar `logger.warning("unconscious vault unavailable; fail-open")` no `except` de `_get_unconscious_vault`.

**Teste.** `pytest -q tests/test_encrypted_unconscious.py` (exist) + novo:
```python
def test_fail_open_is_visible_and_not_mock(monkeypatch, tmp_path):
    monkeypatch.setitem(sys.modules, "tenseal", None)  # força ImportError
    from server import homeostatic_coupling as hc
    hc._UNCONSCIOUS_VAULT = None
    hc._UNCONSCIOUS_FAILED = False
    out = hc.compute_band_modulated_sampling(run_root=tmp_path, gate=0.5)
    assert out["vault_mode"] == "unavailable"
    assert out["unconscious_failed"] is True
    headers = hc.coupling_headers({"state": {}, "couple_info": out})
    assert headers["X-OmniMind-Unconscious-Failed"] == "1"
```
Testar tamper (ciphertext adulterado) falha fechado em `unconscious_influence`, não vira zero silencioso; e latência/noise não altera a porta de decodificação.

**safe_during_battery:** **sim** para o patch aditivo (default preservado, novo header/métrica); **efeito após restart** do processo Python. Não altera a bateria.

---

### C11 — Renomear Q_η para índice de pressão; não interpretar como libido

**Domínios.** [transposicao_real_maquina] primário — índice ponderado de energia/térmica/pressão/nociceção. [escopo_documental] secundário — POLO/TEORIA usam linguagem pulsional. [simulacao_dados_humanos] não aplicável.

**Arquivos/linhas verificadas.**
- `crates/omnimind-spiking/src/pulsional.rs:20–29` — `q_eta = 0,40*rapl + 0,20*thermal + 0,20*pressure + 0,20*nociceptive`, clamp 0–1.
- `pulsional.rs:86–94` — `EnergyRankPrediction` com `is_model_estimate: bool`.
- `docs/POLO...:37–40` — chamada “Excitação endógena (Q_η)” e “polo pulsional”.
- `docs/TEORIA...:358–360` (tabela de vínculo) — desejo/falta como H/M.

**Proposta.** Renomear campo para `pressure_index`, com `#[serde(alias = "q_eta")]` para compatibilidade; documentar pesos como priors; manter `is_model_estimate` nos rankings; não usar “pulsão/libido” em saídas operacionais.

**Diff (`pulsional.rs`):**
```rust
pub struct EnergyVector {
    #[serde(alias = "q_eta")]
    pub pressure_index: f64,
    ...
}
impl EnergyVector {
    #[deprecated(note = "use pressure_index; é índice de pressão, não libido")]
    pub fn q_eta(&self) -> f64 { self.pressure_index }
}
```
Ajustar `predict_energy_ranks` para receber `pressure_index` e manter `is_model_estimate=true`.

**Teste.** `cargo test -p omnimind-spiking pulsional::tests::` (novo): `pressure_index == 0,40*a+0,20*b+0,20*c+0,20*d` com clamp; JSON roundtrip com chave antiga `q_eta` via alias; `is_model_estimate == true`.

**safe_during_battery:** **sim** — rename com alias e mesma numeração; rebuild sem restart. Renomear sem alias quebraria consumidores e seria **nao**.

---

### C12 — 4º elo: guarda formal, resultado nulo atual

**Domínios.** [transposicao_real_maquina] primário — histerese formal. [escopo_documental] secundário — POLO §3/§6. [simulacao_dados_humanos] não aplicável.

**Arquivos/linhas verificadas.**
- `crates/omnimind-spiking/src/pulsional.rs:31–83` — `FourthKnotRegister` (0,25/0,10), `step_with_dt`, tensão `max(|drive−ego|, |inconsistency|)`, decaimento.
- `docs/POLO...:151–161` — tabela: coupled+4º e coupled sem 4º idênticos (3,6380/1,92/0,4521/45,00); p=1,0; explicação de que a perturbação não tensiona.
- `POLO...:311` — “resultado nulo (p=1,0)”.

**Proposta.** Manter como guard/shadow; remover qualquer afirmação de “previene deriva irreversível”; documentar que o resultado atual é nulo e que a eficácia é hipótese não testada; expor estado/limiares e testar multi-regime.

**Diff (comentário/doc em `pulsional.rs`):**
```rust
/// Registrador de 4º elo (sinthoma) como **guia/shadow**.
/// Na bancada atual (perturbação moderada) não houve efeito vs. sem 4º elo (p=1,0);
/// não afirmar prevenção de deriva irreversível sem teste multi-regime.
```
e incluir `register_active`, `threshold_on/off`, `tension` no summary de telemetria.

**Teste.** `cargo test -p omnimind-spiking pulsional::tests::fourth_knot::` (novo): (a) tensão lenta dentro do deadband não ativa; (b) passo grande >0,25 ativa e decai; (c) duas perturbações moderadas idênticas produzem mesmo estado (prova de determinismo/nulo); (d) `dt` 0,001 vs 60 não cria salto anômalo (time-normalized).

**safe_during_battery:** **sim** — comentário/telemetry; sem mudança de limiar. Ajustar limiares ou ligar/desligar em produção seria **nao**.

---

### C13 — Versionar e sensibilizar métricas temporais/topológicas

**Domínios.** [transposicao_real_maquina] primário — proxies de estado. [escopo_documental] secundário — rótulos em POLO/TEORIA. [simulacao_dados_humanos] não aplicável.

**Arquivos/linhas verificadas.**
- `crates/omnimind-integration-loop/src/compute/temporal.rs:46–155` — multiplicity, collapse_risk, sigma/betti states, φ bands (99–110), φ scale flags (133–155).
- `crates/omnimind-kernel-core/src/topological.rs:88–98` — proxy Φ.
- `crates/omnimind-integration-loop/src/loop_engine.rs:1487–1490` — `phi_provenance`.

**Proposta.** `metric_version`/`formula_id`/`provenance` na saída; limiares como config; separar `collapse_risk` (modelo) de `structural_fragmentation` (topologia); análise de sensibilidade documentada; nunca interpretar como clínico.

**Diff (`temporal.rs`, antes do `result.insert` final):**
```rust
result.insert("metric_version".to_string(), serde_json::json!("temporal-v1"));
result.insert("formula_id".to_string(), serde_json::json!("collapse_v1"));
result.insert("parameters".to_string(), serde_json::json!({
    "sigma_anchor": sigma_state_anchor,
    "multiplicity_weight": 0.55,
    "omega_weight": 0.20,
    "sigma_topology_weight": 0.15,
    "temporal_delta_weight": 0.10,
}));
```
Publicar `phi_is_proxy` junto a `phi_provenance`.

**Teste.** `cargo test -p omnimind-integration-loop compute::temporal::tests::` (novo): varrer σ 0,01–0,50 e betti_0 1–8; assert rótulos estáveis por faixa documentada, ausência de NaN, `metric_version` constante; T3/T10 com PyPhi em grafos pequenos apenas como diagnóstico.

**safe_during_battery:** **sim** — metadado aditivo com default preservado; rebuild sem restart. Mudar limiares seria **nao**.

---

### C14 — Não usar a saída do runtime como instrumento clínico/educacional sem validação

**Domínios.** [simulacao_dados_humanos] primário — é exatamente o domínio de dados humanos por coabitação: avaliação clínica/escolar exige instrumento validado, normas, consentimento, humano no loop e revisão de harm. [escopo_documental] secundário — páginas do Livro 1 (195–196, 205, 215, 228) sobre avaliação/intervenção por processos/baterias. [transposicao_real_maquina] terceário — o runtime é apoio formal.

**Arquivos/linhas verificadas.**
- `docs/TEORIA...:227–242` — §4.3/§4.4: descritividade, métricas não discriminativas, limites.
- `TEORIA...:269–287` — §5.3/§5.4: escopo VM L4 vs i5, planos de registro, o que é e o que não é reproduzível.
- `docs/POLO...:196` — aviso contra “selo ontológico” e contra equiparar latência computacional a inconsciente clínico.
- Páginas do Livro 1 citadas no relatório anterior (195–196/205/215/228) não foram relidas nesta passada; usar a versão anterior como referência, não como verificação nova.

**Proposta.** Inserir um bloco “Uso permitido / proibido” no TEORIA §4.4 e no POLO §6; declarar `clinical_instrument=false`, `educational_instrument=false`, `human_in_loop_required=true`; se houver endpoint, exigir consentimento/registro/revisão de harm. Sem isso, a saída é apoio estruturado, não instrumento.

**Diff (Markdown, TEORIA §4.4):**
```markdown
> **Uso:** as saídas de `dominant_panksepp`, `tryte_sum`, `mesh_loss`, `eff_rank`
> e do frame 28D são representações/agregados de runtime. Não são instrumentos
> clínicos/educacionais. Uso com dados humanos exige instrumento validado,
> normas, consentimento, humano no loop, registro de decisão e revisão de harm.
```
e em `POLO §6`, análogo com “não é selo ontológico”.

**Teste.** `pytest -q tests/test_scope_guard.py` (novo) lendo um módulo de escopo:
```python
from runtime_scope import SCOPE
def test_runtime_is_not_clinical_or_educational_instrument():
    assert SCOPE["clinical_instrument"] is False
    assert SCOPE["educational_instrument"] is False
    assert SCOPE["human_in_loop_required"] is True
```
Incluir teste de que nenhum endpoint/config faria `true` sem flag explícita de override aprovado.

**safe_during_battery:** **sim** — documentação/metadata; sem restart. Se a implementação criar um guard bloqueante em endpoint vivo, isso é **nao** (muda comportamento).

---

### C15 — Escopar φ_s/Big Φ/IIT 4.0 e não comparar bits entre versões

**Domínios.** [escopo_documental] primário — rótulos/limites nos papers. [transposicao_real_maquina] secundário — metodologia de medição. [simulacao_dados_humanos] não aplicável.

**Arquivos/linhas verificadas.**
- `docs/POLO...:192–197` — φ_s 0,017479 ibits com cobertura 90,62% (29/32) e Big Φ 2695,57; 0,0 em janelas 37–56%/84,38–87,50%; IIT_3_0 0,495119 bits/31 distinções/264,57 s; N≥7 proibitivo; superclusters N=4–6; sonda N=5.
- `POLO...:206–239` — fases F1/F2/F3, sensibilidade entre formalismos, fragmentos, heterogeneidade de cobertura.
- `POLO...:311` — nulos/limites.
- `crates/omnimind-integration-loop/src/compute/temporal.rs:99–110` — bandas φ 0–1 (não φ_s).

**Proposta.** Tabela de proveniência: valor | formalismo (IIT_3_0/IIT_4_0_2026/gaussiano) | N | cobertura TPM | versão PyPhi | custo | comparabilidade. Rótulo φ_s 0,0 como “abaixo de detecção na cobertura”, não “nenhuma integração”. Nunca comparar bits entre IIT_3_0 e 4_0; usar sonda intervencional para causalidade; pre-registrar e reportar nulos.

**Diff (Markdown, POLO §5.2):**
```markdown
| φ_s 0,017479 | IIT_4_0_2026 | supercluster N=4–5 | 90,62% (29/32) | PyPhi 2.0.0rc5... | — | não comparável a IIT_3_0 |
| φ_s 0,0 | IIT_4_0_2026 | mesmo recorte | 37–56% / 84,38–87,50% | idem | — | abaixo de detecção, não "zero integration" |
```
e no §6: “bits não são transferíveis entre formalismos/coberturas”.

**Teste.** `pytest -q tests/test_iit_provenance.py` (novo): parser de JSON de relatório exige `formalism`, `N`, `coverage`, `pyphi_version`, `cost_s`; rejeita linha sem esses campos; assert de que `IIT_3_0` e `IIT_4_0_2026` aparecem com `comparable=false`.

**safe_during_battery:** **sim** — documentação/metadado; sem restart.

---

### C16 — Completar a regra de decisão F1/F2/F3

**Domínios.** [escopo_documental] primário — a regra está no POLO §4. [transposicao_real_maquina] secundário — implementação em Python. [simulacao_dados_humanos] não aplicável.

**Arquivos/linhas verificadas.**
- `docs/POLO...:165–179` — tabela F0–F3, 9 ensaios/regime; F1/F2 `resonance_score=0,2000` e `neutro`; F3 `ajuda`; texto diz que só F3 adapta `effective_alpha` e emite ajuda com `resonance_score>0,08`.
- `scripts/unified_music_quimb_battery.py:71–76` — `_f3_adapt_alpha`: >0,08 → `ajuda` e alpha*1,1 (teto 0,025); <−0,18 → `atrapalha`; senão `neutro`.
- `:103–111` — a função é chamada **só** em `regime == "F3"`; F1/F2 ficam `neutro` com alpha original.

**Proposta.** Documentar a regra como pseudocódigo com gate de regime; renomear `_f3_adapt_alpha` → `_f3_only_adapt_alpha` (ou `--gate-regimes F3`); publicar tabela esperada F0–F3 e teste de que F1/F2 com 0,20 permanecem `neutro`, F3 vira `ajuda`. Se a intenção for que F1/F2 também se adaptem, isso é mudança de comportamento e precisa de decisão/avaliação, não só doc.

**Diff (Markdown, POLO §4):**
```text
if regime != "F3": verdict = "neutro"; alpha_eff = alpha_base
elif resonance_score >  0.08: verdict = "ajuda";    alpha_eff = min(0.025, alpha*1.10)
elif resonance_score < -0.18: verdict = "atrapalha"; alpha_eff = max(0.003, alpha*0.65)
else:                         verdict = "neutro";    alpha_eff = min(0.025, max(0.003, alpha*1.05))
```
e no script:
```python
def _f3_only_adapt_alpha(alpha: float, resonance_score: float) -> tuple[float, str]:
    ...
```
mantendo a chamada atrás de `if regime == "F3"`.

**Teste.** `pytest -q scripts/tests/test_unified_music_battery.py` (novo): (a) `_f3_only_adapt_alpha(0.01, 0.20) == ("ajuda")`; (b) `(0.01, -0.20) == ("atrapalha")`; (c) `(0.01, 0.0) == ("neutro")`; (d) rodada F1 com res=0,20 e F2 com res=0,20 → ambos `neutro` e alpha inalterado; (e) F3 → `ajuda`.

**safe_during_battery:** **sim** — rename/doc com comportamento idêntico; rebuild do script não afeta supervisor/llama. Mudar o gate para todos os regimes seria **nao** (muda resultados da bateria).

---

### C17 — `recovery_steps = 45,00 ± 0,00` é protocolo, não medida

**Domínios.** [escopo_documental] primário — redação/interpretação no POLO. [transposicao_real_maquina] secundário — métrica de simulação determinística. [simulacao_dados_humanos] não aplicável.

**Arquivos/linhas verificadas.**
- `docs/POLO...:151–161` — horizonte 80, pulso em 15≤t<35, recovery em 35–79 (45 passos); `recovery_steps` 45,00±0,00 no acoplado e 0,00 no congelado; p=1,0 vs sem 4º elo.
- `POLO...:311` — “reflete o horizonte fixo de 80 passos”.
- `pulsional_body_ablation_study.py` **não existe** no repositório (busca por `recovery_steps` retorna só Polo e a cópia do relatório anterior).

**Proposta.** Renomear para `protocol_recovery_steps` e publicar metadados `horizon_steps=80`, `pulse_window=[15,35)`, `measurement_window=[35,80)`, `deterministic=true`; reportar separadamente time-to-threshold com horizonte variado e distribuição; não usar como eficácia.

**Diff (Markdown, POLO §3.1/§6):**
```markdown
| protocol_recovery_steps | 45,00 ± 0,00 | geometria: 80−35; determinístico; não é eficácia |
```
e no §6: “45,00 é contagem de passos do protocolo, não velocidade de recuperação”.

**Teste.** `pytest -q tests/test_protocol_recovery.py` (novo) com registro sintético:
```python
def test_protocol_recovery_is_geometry_not_effect():
    r = load_synthetic_ablation()
    assert r["protocol_recovery_steps"] == 45.0
    assert r["horizon_steps"] == 80
    assert r["deterministic"] is True
    assert "effect_size" not in r  # não reportar d/Cohen como inferência
```
Incluir variação de horizonte (60/80/100) e assert que o valor muda com a janela, provando que é protocolo.

**safe_during_battery:** **sim** — documentação/template; sem restart. Se for implementado novo script de medição, é **sim** para dev, mas não deve substituir a bateria atual sem pré-registro.

---

### C18 — H0_granger p=0,257: controle negativo correto, com poder declarado

**Domínios.** [escopo_documental] primário — redação/estatística do Polo. [transposicao_real_maquina] secundário — procedimento de teste. [simulacao_dados_humanos] não aplicável (não há dados humanos nesta aresta).

**Arquivos/linhas verificadas.**
- `docs/POLO...:184–186` — H0_granger: 1000 permutações, 0,993919 vs 0,985092, p=0,257, “não rejeição para aresta única”.
- `POLO...:311` — “não discriminou fidelidade isolada de aresta”.
- `docs/TEORIA...:373` — menciona p=0,0447 na aresta e permutation p=0,257; estabilidade do protocolo.

**Proposta.** Reportar poder/MDES, número de arestas testadas, correção para múltiplas comparações, detalhe de permutação (estatística, semiorganização, semente) e formulação explícita “não rejeição nesta amostra”, não “prova de ausência”. Incluir simulação de poder sob efeito esperado e teste de tipo I sob nulo.

**Diff (Markdown, POLO §5.1/§6):**
```markdown
H0_granger: p=0,257 para aresta única (1000 permutações). Não rejeição;
poder/MDES não reportados nesta versão. Não é prova de ausência de efeito.
Arestas testadas: N=...; correção: ...; semente: ... .
```
e um apêndice “poder: simulação com n=..., efeito d=..., α=0,05, 1000 reps”.

**Teste.** `pytest -q tests/test_granger_power.py` (novo): (a) sob nulo, taxa de rejeição ≈ 0,05 com 1000 permutações; (b) curva de poder para d=0,2/0,5/0,8 reporta MDES; (c) um teste com duas arestas aplica correção e reporta q-valor; (d) o relatório exige `power`/`mdes` ou marcado `not_reported`.

**safe_during_battery:** **sim** — análise/documentação; sem restart. Se for reexecutar a bateria para estimar poder, isso **nao** deve invalidar a série atual sem novo pré-registro.

---

## 4. Ordem sugerida de aplicação

1. **Sem risco de comportamento (sim):** C7, C11, C12, C13, C4, C5, C14, C15, C16, C17, C18. Começar por C7/C11 (rename com alias/comentário) e C16/C17 (regra/protocolo documentados).
2. **Aditivo com efeito após restart (sim para patch):** C10 (alerta/header), C4/C13 se forem só metadado.
3. **Semântico/estado (nao):** C1, C2, C3, C6, C9. Exigir janela, backup/restoration point, rebuild/restart e reexecução pré-registrada; não misturar com a bateria atual.

## 5. Limites desta entrega

- Somente leitura no repositório; sem build, sem `cargo test`, sem `pytest`, sem execução de runtime. Os diffs são propostas de patch, não patches aplicados.
- Não verifiquei binário em execução vs fonte, nem alterações não commitadas (`Cargo.lock` modificado e `runtime_config/` não rastreado já estavam presentes antes desta tarefa; não os toquei).
- As páginas dos dois livros citadas no relatório anterior não foram relidas nesta passada; as referências bibliográficas seguem o que o relatório anterior registrou.
- Nenhum resultado autoriza uso clínico, educacional ou de segurança.
