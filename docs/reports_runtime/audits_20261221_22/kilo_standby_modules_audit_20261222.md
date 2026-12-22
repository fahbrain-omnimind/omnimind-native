# Auditoria: KernelBasalStandbyDirective + ModuleExecutor::run_closed_loop + dl_closed_loop

**Data:** 2026-12-22  
**Build:** 336c53c916cf  
**Escopo (somente leitura):** `crates/omnimind-integration-loop/` e métricas de runtime em `/tmp/omnimind/run/`.  
**Nenhum arquivo do repositorio foi editado.**

---

## 1. Contexto das metricas coletadas

### /tmp/omnimind/run/integration-loop/metrics.json (ciclo 169998)

| Campo | Valor | Fonte |
|-------|-------|-------|
| `standby.value` | `true` | `KernelBasalStandbyDirective` (service.rs:863-865) |
| `engine.standby_mode` | `"productive_standby"` | `LoopCycleResult::complexity_metrics` (loop_engine.rs:1102-1105) |
| `modules_executed` | `{"names": [], "value": 0}` | `ModuleExecutor::run_closed_loop` (service.rs:858) |
| `modules_expected` | `7` | `executors::standard_specs` (service.rs:859, EXPECTED_MODULES = service.rs:54) |
| `dl_closed_loop` | `null` | `self.engine.get("dl_closed_loop").unwrap_or(Null)` (service.rs:868) |
| `domain_adapter` | `null` | idem (service.rs:869) |
| `status` | `"degraded"` | `degradation_reason()` != None (service.rs:1434-1438) |
| `reason` | `"ciclo 169998 executou 0/7 modulos"` | `CycleSnapshot::degradation_reason` (service.rs:439-446) |
| `last_error` | `"ciclo 169998 executou 0/7 modulos"` | 同上 |
| `cycles_ok` / `cycles_total` | 119004 / 119004 | service loop (service.rs:1426-1429) |

### /tmp/omnimind/run/kernel-core/metrics.json (ciclo 51556)

`status = "operational"`, todos os engines (`bio_neuro`, `desire`, `dodecatiad`, `freud10d`, `kernel`, `multilattice`, `quantum_bridge`) reportam `"status": "operational"`, `last_error = null`. O kernel-core nao entra em standby produtivo; apenas o integration-loop o faz. Isso confirma que a degradacao e o `dl_closed_loop = null` sao fenomenos isolados do integration-loop sob `standby = true`.

---

## 2. Por que standby=True desliga os 7 modulos (0/7) e marca status=degraded

### Fluxo de decisao (causalidade exata)

1. `execute_cycle_sync` e chamado a cada tick do servico (service.rs:1376: `engine.execute_cycle_sync(true)`).
2. Dentro de `execute_cycle_sync` (loop_engine.rs:1194), apos injetar o feedback da camada OS (linhas 1206-1214), ocorre o **gate de standby produtivo** (loop_engine.rs:1216-1229):
   - A frescura do pulso basal e lida do arquivo `kernel_basal_pulse` (`read_basal_pulse_freshness_s`).
   - `compute_kernel_basal_standby_directive` (federation.rs:312-347) engata `engaged = true` quando: pulso fresco (<= 600s), `collapse_risk_index < 0.55`, `recovery_capacity_index >= 0.25`, `crisis_pressure_index < 0.70` e o ciclo de standby nao bateu o teto.
   - Se `directive.engaged`, ha um **return antecipado** em `productive_standby_cycle(&directive)` (loop_engine.rs:1224-1227).
3. `productive_standby_cycle` (loop_engine.rs:1089-1122) define `success = true`, `productive_standby = true`, carrega `phi`/`triad` do ultimo ciclo, publica o estado basal no workspace (`publish_kernel_basal_standby`, linhas 1111-1115) e avança o observador de admissibilidade (`update_admissibility`, linha 1118). **Nunca chama `run_closed_loop`.** Nao empurra nada para `modules_executed`. Nao insere `dl_closed_loop`/`domain_adapter`/`spiking_shadow`/`music_resonance_shadow` em `complexity_metrics`.
4. Como o `return` antecipado de `productive_standby_cycle` pula a secao de execução de modulos (loop_engine.rs:1231-1277, onde `self.executor.run_closed_loop` seria chamado na linha 1233), `modules_executed` fica vazio `[]`.
5. `degradation_reason` (service.rs:423-448) retorna `Some(...)` quando `self.modules.len() < EXPECTED_MODULES` (7), gerando a mensagem `"ciclo {} executou {}/{} modulos"` (service.rs:439-446) — exatamente o `last_error` e `reason` observados.
6. No loop do servico (service.rs:1434-1439), `degradation_reason().is_some()` define `status = "degraded"`. Caso contrario seria `"operational"`.

### Resposta curta (1)

`standby = true` significa que o gate de `KernelBasalStandbyDirective` engatou o modo `productive_standby`; esse modo propicia um **return antecipado** antes de `ModuleExecutor::run_closed_loop` ser invocado, logo nenhum dos 7 modulos canonicos (`sensory_input`, `qualia`, `narrative`, `meaning_maker`, `expectation`, `imagination`, `sovereign_logic` — executors.rs:36-54) e executado. Com `modules_executed = [] < EXPECTED_MODULES (7)`, `degradation_reason` emite `"ciclo N executou 0/7 modulos"` e o servico fixa `status = "degraded"`. Nao e uma falha de execucao: e uma exclusao proposital de todo o ciclo fechado de modulos em prol de um ciclo "leve" que so mantem o workspace e a admissibilidade quentes.

---

## 3. Por que dl_closed_loop fica None

`dl_closed_loop` (e `domain_adapter`, `spiking_shadow`, `music_resonance_shadow`) sao inseridos em `result.complexity_metrics` **apenas na trilha do ciclo completo**, apos a execucao dos modulos: o bloco que constroi `dl_dunker`/`domain_coupling` e insere `dl_closed_loop` fica em `loop_engine.rs:1625-1766`, dentro de `execute_cycle_sync`, apos a secao de modulos (linhas 1530+).

Como `productive_standby_cycle` retorna cedo (loop_engine.rs:1226) **antes** de chegar ao bloco do Dunker/dl_closed_loop, a chave `"dl_closed_loop"` nunca e inserida em `complexity_metrics`. Em `service.rs:868`, `self.engine.get("dl_closed_loop").cloned().unwrap_or(Value::Null)` produz `null` no `metrics.json`.

### Resposta curta (2)

`dl_closed_loop` fica `null` porque e populado somente no caminho do ciclo completo (após `run_closed_loop`), que e pulado inteiramente pelo return antecipado de `productive_standby_cycle` quando `standby = true`. O servico, por sua vez, expõe a chave como `unwrap_or(Value::Null)`, resultando em `dl_closed_loop: null`.

---

## 4. Propostas concretas de alteracao em Rust

Objetivo: manter os **modulos simbolicos** (`narrative`, `meaning_maker`, `sovereign_logic`) e de **memória/homeostase** (`sensory_input`, `qualia`, feedback OS) da malha operando em segundo plano mesmo sem turno LLM ativo, sem marcar o ciclo como `degradado`.

Observacao importante: todos os 7 modulos sao **determinísticos e sem LLM** (executors.rs header: "Zero RNG"; leem `/proc` e operam sobre embeddings do workspace). Logo nao e necessario um turno LLM para rodar um subconjunto deles em standby.

### 4.1. Criar `standby_specs()` em `executors.rs`

Adicionar, ao lado de `standard_specs()` (executors.rs:37-54), um vetor de modulos de standby leve:

```rust
/// Modulos do ciclo fechado que continuam rodando em standby produtivo.
/// Sao determinísticos, sem dependencia de turno LLM, e cobrem ingresso de
/// soma, memoria fenomenal, semantica e decisao executiva neutrosófica.
pub fn standby_specs() -> Vec<ModuleInterfaceSpec> {
    let mk = |name: &str, role: &str, desc: &str| ModuleInterfaceSpec {
        name: name.to_string(),
        produces_output: true,
        expects_embedding: true,
        role: role.to_string(),
        description: desc.to_string(),
    };
    vec![
        mk("sensory_input", "ingress", "Raw host signal ingestion (/proc + workspace)"),
        mk("qualia", "phenomenal", "Dendritic qualia integration layer (memory/homeostasis)"),
        mk("meaning_maker", "semantic", "Meaning extraction and semantic density (symbolic)"),
        mk("sovereign_logic", "executive", "Neutrosophic sovereign decision layer (symbolic)"),
    ]
}
```

Constante de suporte:

```rust
pub const STANDBY_MODULES: usize = 4; // comprimento de standby_specs()
```

### 4.2. Rodar `standby_specs()` dentro de `productive_standby_cycle` (`loop_engine.rs`)

Substituir o corpo "vazio" de `productive_standby_cycle` (loop_engine.rs:1089-1122) por uma execução real do subconjunto de standby, escrevendo os outputs no workspace (para manter memoria/homeostase quente) e preenchendo `modules_executed` e `phase_traces`:

```rust
fn productive_standby_cycle(&mut self, directive: &KernelBasalStandbyDirective) -> LoopCycleResult {
    let start = now_epoch();
    self.cycle_count += 1;
    self.total_cycles_executed += 1;
    let mut result = LoopCycleResult::new(self.cycle_count);
    result.success = true;
    result.productive_standby = true;
    if let Some(t) = &self.last_triad {
        result.phi_estimate = t.phi;
    }
    result.digital_resonance = 0.609;
    result.digital_freedom = 0.5;
    result.duration_s = now_epoch() - start;

    // Executa o subconjunto simbolico/memoria/homeostase sem turno LLM.
    let mut ws_embeddings = self.workspace.all_embeddings();
    let outputs = self.executor.run_closed_loop(
        &mut ws_embeddings,
        &self.previous_embeddings,
        self.cycle_count,
    );
    for out in &outputs {
        let emb_norm = compute::compute_vector_norm(&out.embedding);
        result.phase_traces.push(PhaseTrace {
            phase_index: result.phase_traces.len() as u8,
            module_name: out.module_name.clone(),
            success: out.success,
            confidence: out.confidence,
            embedding_norm: emb_norm,
            delta_norm_prev_cycle: None,
            delta_norm_prev_phase: None,
            metrics: out.metrics.clone(),
        });
        if out.success {
            result.modules_executed.push(out.module_name.clone());
            let mut meta = Map::new();
            meta.insert("confidence".to_string(), json!(out.confidence));
            meta.insert("metrics".to_string(), Value::Object(out.metrics.clone()));
            meta.insert("standby".to_string(), json!(true));
            self.workspace
                .write_module_state(&out.module_name, &out.embedding, meta);
        } else {
            result.errors.push(format!("standby module {} failed", out.module_name));
        }
    }
    self.previous_embeddings = ws_embeddings.clone();

    // Mantem os indices derivados do ciclo completo (plica/dunker) ativos
    // mesmo em standby, para que dl_closed_loop nao fique None.
    self.insert_standby_engine_metrics(&mut result);

    result.complexity_metrics.insert(
        "standby_mode".to_string(),
        json!(directive.mode),
    );
    if let Some(rep) = &self.last_os_feedback {
        result
            .complexity_metrics
            .insert("os_feedback".to_string(), rep.summary_json());
    }
    self.publish_kernel_basal_standby(directive);
    self.update_admissibility(&result);
    self.push_history(result.clone());
    self.consecutive_standby += 1;
    result
}
```

Onde `run_closed_loop` seria chamado com `standby_specs()` — como a assinatura atual (executors.rs:499) itera `standard_specs()` internamente, e necessario um parâmetro ou uma nova funcao. Proposta de assinatura opcional:

```rust
pub fn run_closed_loop_specs(
    &mut self,
    workspace_embeddings: &mut HashMap<String, Vec<f64>>,
    prev_embeddings: &HashMap<String, Vec<f64>>,
    cycle_number: u64,
    specs: &[ModuleInterfaceSpec],
) -> Vec<ModuleOutput>
```

e `run_closed_loop` passa `standard_specs()`; `productive_standby_cycle` passa `standby_specs()`.

### 4.3. Manter `dl_closed_loop` / `domain_adapter` ativos em standby

Criar um helper `insert_standby_engine_metrics(&mut self, result: &mut LoopCycleResult)` que reproduce, de forma leve, o bloco Dunker + KnowledgeDomainAdapter atualmente restrito ao ciclo completo (loop_engine.rs:1625-1766), usando `result.phi_estimate`, `result.digital_freedom`, `result.errors.len()` e `self.phi_progression`, e insira `"dl_closed_loop"` e `"domain_adapter"` em `result.complexity_metrics`. Assim:

- `service.rs:868` deixa de retornar `null` para `dl_closed_loop`.
- `service.rs:1393-1401` preenche `bus_summary.recommended_stance`, `damping_ratio_xi` e `symbolic_modulation_bias` tambem em ciclos de standby.

### 4.4. Nao marcar `degraded` quando standby executa seu subconjunto

Ajustar `degradation_reason` (service.rs:423-448) para tratar ciclo de standby com subconjunto executado como operacional, nao degradado:

```rust
if self.standby {
    if self.modules.is_empty() {
        return Some(format!(
            "ciclo {} executou 0/{} modulos (standby vazio)",
            self.cycle, STANDBY_MODULES
        ));
    }
    return None; // standby com subconjunto simbolico/memoria ativo
}
if !self.success { ... }
if !self.errors.is_empty() { ... }
if self.modules.len() < EXPECTED_MODULES {
    return Some(format!("ciclo {} executou {}/{} modulos", self.cycle, self.modules.len(), EXPECTED_MODULES));
}
None
```

Alternativa mais conservadora: trocar `status` para `"standby_operational"` quando `productive_standby && !modules.is_empty()`, preservando `"degradado"` apenas para falhas reais. A escolha depende de se o supervisor considera standby como estado nominal.

### 4.5. Ajustar `modules_expected` em standby

Em `service.rs:859`, quando `self.standby == Some(true)`, reportar `STANDBY_MODULES` (ou o tamanho de `standby_specs()`) em vez de `EXPECTED_MODULES (7)`, para que o painel nao apresente um falso "0/7" quando o subconjunto de standby esta cumprindo seu papel.

---

## 5. Evidencias-chave (arquivo:linha)

- `KernelBasalStandbyDirective` e `compute_kernel_basal_standby_directive`: `crates/omnimind-integration-loop/src/federation.rs:274-347`
- `ModuleExecutor::run_closed_loop` + `standard_specs` (7 modulos): `crates/omnimind-integration-loop/src/executors.rs:499-513` e `:37-54`
- `execute_cycle_sync` com gate de standby e return antecipado: `crates/omnimind-integration-loop/src/loop_engine.rs:1194-1229`
- `productive_standby_cycle` (sem modulos, sem dl_closed_loop): `crates/omnimind-integration-loop/src/loop_engine.rs:1089-1122`
- Bloco `dl_closed_loop`/`domain_adapter` so no ciclo completo: `crates/omnimind-integration-loop/src/loop_engine.rs:1625-1766`
- `degradation_reason` gera "executou N/7 modulos": `crates/omnimind-integration-loop/src/service.rs:423-448`
- Loop do servico define `status = "degraded"`: `crates/omnimind-integration-loop/src/service.rs:1434-1438`
- Exposicao `dl_closed_loop` como `null`: `crates/omnimind-integration-loop/src/service.rs:868`
- Metrica observada: `/tmp/omnimind/run/integration-loop/metrics.json` (ciclo 169998)
