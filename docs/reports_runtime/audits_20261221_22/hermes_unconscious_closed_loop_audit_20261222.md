# Auditoria do closed-loop de integração — `standby=True`, `0/7` e `dl_closed_loop=None`

**Data:** 2026-12-22 (UTC)  
**Escopo:** auditoria somente leitura de `/content/omnimind-native` e de `/tmp/omnimind/run/integration-loop`.  
**Nenhum arquivo do repositório foi editado.** O único artefato escrito é este relatório.

---

## 0. Resumo executivo

1. **O `0/7` não é falha do `ModuleExecutor`.** O executor executa 7/7 nos ciclos cheios (verificado no SQLite: ciclo 171170 com `modules_count=7` e `dl_closed_loop` completo). O `0/7` vem do **gate de standby**: `execute_cycle_sync` retorna cedo em `productive_standby_cycle` antes de chamar `run_closed_loop` (`crates/omnimind-integration-loop/src/loop_engine.rs:1236-1243`, `1089-1130`). No binário antigo em execução, esse caminho só publica o estado 5D do kernel basal e não executa os sete módulos.

2. **`dl_closed_loop=None` é consequência direta do mesmo retorno precoce.** O objeto `dl_closed_loop` é inserido apenas no bloco de ciclo cheio, depois da execução dos módulos (`loop_engine.rs:1764-1818`, em especial `1764`). O standby nunca chega lá. O serviço monta `engine` a cada ciclo a partir do resultado e faz `self.engine.get("dl_closed_loop").cloned().unwrap_or(Value::Null)` (`crates/omnimind-integration-loop/src/service.rs:869`). Sem a chave, o JSON publicado é `null`. No SQLite, a última linha de standby tem só `lambda`, `lambda_vibration`, `plitogenic_contradiction` e `standby_mode` em `engine_metrics`; nenhuma linha de `dl_closed_loop` para ciclos de standby.

3. **Por que o standby persiste:** o loop lê `kernel_basal_pulse_latest.json` e só considera frescor + escala (`loop_engine.rs:962-1000`, `federation.rs:312-347`). O pulso usado é `/content/omnimind-native/runtime_config/kernel_basal_pulse_latest.json` (cwd do processo), com `standby_eligible: false` mas escala saudável (`collapse_risk_index=0.06`, `recovery_capacity_index=0.94`, `crisis_pressure_index=0.15`) e timestamp fresco. O loop **não lê `standby_eligible`**; o observador escreve esse campo a partir de condições do writer primário (`crates/omnimind-shadow/src/observer.rs:371-375`, `677-693`). O pulso é reescrito a cada ~600 s quando fica velho (`observer.rs:653-661`, tick de 15 s em `119-122`), então a condição de standby se autorrefina. O resultado é ~96% de ciclos de standby e 1 ciclo cheio a cada ~49 ciclos (verificado: 960 standby / 40 full nos últimos 1000 ciclos).

4. **Há deriva binário/fonte importante.** O processo em execução é o PID 323866, iniciado em 2026-12-21 17:59:02Z, com build `336c53c916cf` e binário antigo. O repositório avançou durante a coleta para `e7b6c24e744e` (commit “keep symbolic/homeostatic subset alive in standby”, 2026-12-22 05:10:31Z), que adiciona `standby_specs`/`run_standby_loop` com **4 módulos** e muda a expectativa de degradação para 4 em standby (`service.rs:439`). Esse fix **não foi rebuildado/depositado**: o binário em execução continua o antigo, por isso ainda reporta `0/7` e `degraded`. Além disso, a fonte atual declara `max_standby_cycles: 24` (`loop_engine.rs:535`), mas o período observado é 49 (cap efetivo ~48 no binário) — outro sinal de binário/fonte divergente a reconciliar.

5. **O “inconsciente digital” (estado 2ª ordem + `dl_closed_loop`) não avança no standby.** A atualização de 2ª ordem de `symbolic_modulation_bias`/`symbolic_velocity` e o cálculo de Dunker/`dl_closed_loop` estão no bloco de ciclo cheio (`loop_engine.rs:1690-1818`, em especial `1705` e `1764`). O standby só executa (no commit novo) um subconjunto de 4 módulos; ele **não** recalcula Dunker, `u_target`, `xi`, `stance` nem o par bias/velocidade. Portanto, mesmo depois de deployar `e7b6c24`, o `dl_closed_loop` continuaria `null` em standby e o estado 2ª ordem continuaria congelado (só um empurrão de 1ª ordem via `bus_feedback.rs:422-426` moveria o bias, sem publicá-lo).

6. **O histórico também não é todo durável.** `SharedWorkspace.history` é memória (`workspace.rs:69`, inicialização em `167`), com limite dinâmico ~2100; o transbordo chama `backend.archive_state`, mas a implementação padrão é no-op (`types.rs:2978`). `save_state_snapshot` grava módulos/cross-predictions/phi, **não** `history` (`workspace.rs:2950-2962`), e o serviço não chama esse snapshot (apenas construi o `SharedWorkspace` em `service.rs:1282`). O SQLite persiste resumo por ciclo (`loop_cycles`) e `phase_traces`/só para ciclos cheios (`service.rs:640-665`). No restart, o serviço restaura `cycle_count`, `total_cycles_executed` e `last_triad` (`service.rs:1305-1311`), mas **não** restaura `symbolic_modulation_bias`, `symbolic_velocity`, `dl_closed_loop` nem o histórico; o construtor zera bias/velocidade em `0.0` (`loop_engine.rs:688-689`), e `restore_from_snapshot` existe (`2241+`) mas não é chamado pelo serviço.

7. **A memória do LLM não enxerga esse estado.** `read_homeostatic_state` lê o `metrics.json` do loop e extrai apenas `phi`, `status` e `cycles_total` (`server/homeostatic_coupling.py:345-420`, em especial `403-407`). O evento `llm_coupling_events` tem `integration_phi`, mas não colunas para `dl_closed_loop`, `recommended_stance`, `damping_ratio_xi`, `symbolic_modulation_bias`, `symbolic_velocity`, `modules_executed` ou `standby` (`homeostatic_coupling.py:41-64`, `647-688`). O bus `integration.cycle` publica `recommended_stance`/`damping_ratio_xi`/`symbolic_modulation_bias`, mas o serviço só preenche eles a partir de `dl_closed_loop` (`service.rs:1393-1401`); em standby o payload do bus tem `null` nos três (verificado: ciclo 171198 vs. 171170). O MCP `homeostatic_pulse` lê o bus (`mcp/omnimind_state_mcp.py:525-587`), então um agente/LLM que consulta o estado homeostático também vê `null` em standby.

**Veredito:** o sintoma é um **gate de standby que desliga o bloco de fechamento simbólico**, combinado com (a) binário antigo não rebuildado, (b) ausência de `dl_closed_loop` no caminho de standby, (c) histórico volátil/truncado e (d) interface do LLM que só lê `phi`. O `0/7` é esperado do binário antigo; o `dl=None` é estrutural no código atual, não apenas um bug de build.

---

## 1. Evidência coletada (leitura-only)

### 1.1 `metrics.json` — `/tmp/omnimind/run/integration-loop/metrics.json`

Amostra em 2026-12-22 ~05:12Z, ciclo 171198:

```text
last_cycle: 171198
status: degraded
last_success: true
last_error: "ciclo 171198 executou 0/7 módulos"
domain.standby.value: true
domain.modules_executed.value: 0   names: []
domain.modules_expected.value: 7
domain.dl_closed_loop: null
domain.domain_adapter: null
domain.workspace_history.value: 2100
domain.workspace_modules.value: 31
domain.engine keys: lambda, lambda_vibration, os_homeostasis_index,
  os_joule_power_w, os_vagus_stress_damping, plitogenic_contradiction,
  standby_mode
```

O arquivo citado na solicitação (ciclo 169955) tem o mesmo padrão: `standby=true`, `modules_executed=0` com `names=[]`, `modules_expected=7`, `dl_closed_loop=null`, `last_error="ciclo 169955 executou 0/7 módulos"`, `status=degraded`, `last_success=true`.

### 1.2 SQLite — `/tmp/omnimind/run/integration-loop/state.sqlite`

Últimas linhas (amostra):

```text
cycle 171198: standby=1, modules_count=0, errors_count=0
engine_metrics daquele cycle: lambda, lambda_vibration,
  plitogenic_contradiction, standby_mode   (sem dl_closed_loop)
phase_traces daquele cycle: 0 linhas
último dl_closed_loop: cycle 171170 (ciclo cheio, modules_count=7)
```

Valores do último ciclo cheio (171170), para comparar com o standby:

```text
recommended_stance        = WitnessAudit
damping_ratio_xi          = 1.0039745591876794
symbolic_modulation_bias  = -0.12116631312681056
symbolic_velocity         = 0.028555813948736762
u_target                  = 0.03809229106317441
natural_period_tau        = 3.0
jacobian_stable           = true
max_real_eigenvalue       = -0.33333333333333326
```

No standby (171198), esses mesmos campos não existem em `engine_metrics`; o bus publica `null` para eles (ver §1.4).

Contagens recentes:

```text
últimos 1000 ciclos: 960 standby, 40 full (4,0% full)
padrão de runs: 47 standby + 1 full, repetido a cada ~49 ciclos
cycles com dl_closed_loop nos últimos 2000: 41
cycles com phase_traces nos últimos 2000: 41
```

Ou seja: ~96% dos ciclos não têm `dl_closed_loop`, não têm `phase_traces` e publicam `modules=0`.

### 1.3 Pulso basal e observador

`/proc/323866/cwd` = `/content/omnimind-native`; o serviço foi iniciado com `--state-dir /tmp/omnimind/run/integration-loop`. Em `service.rs:957-963`, os caminhos de pulso são:

1. `state_dir/kernel_basal_pulse_latest.json` (não existe);
2. `/run/omnimind/kernel_basal_pulse_latest.json` (não existe);
3. `runtime_config/kernel_basal_pulse_latest.json` (relativo ao cwd → `/content/omnimind-native/runtime_config/...`, existe);
4. `/tmp/omnimind/kernel_basal_pulse_latest.json` (não existe).

O arquivo usado tem 433 bytes e conteúdo essencial:

```json
{
  "timestamp_utc": "2026-12-22T05:07:23.756098909+00:00",
  "standby_eligible": false,
  "status": "nominal",
  "scale": {
    "collapse_risk_index": 0.06,
    "crisis_pressure_index": 0.15,
    "recovery_capacity_index": 0.94
  },
  "source": "omnimind-shadow/gemelo_observer"
}
```

O observador roda como `omnimind-gemelo-daemon --mode observer` e reescreve esse pulso quando ele fica mais velho que `fresh_enough_threshold_s=600` (`observer.rs:653-661`), com tick de 15 s (`observer.rs:119-122`). Por isso o pulso é renovado a cada ~10 min e a condição de standby se mantém.

O cálculo de `standby_eligible` no observador exige writer primário canônico, idade ≤ `standby_window_s` (1800 s), `sigma >= 0.60` (ou suporte distribuído), `maat >= 0.50` e canonical ok (`observer.rs:371-375`). O pulso publica esse booleano (`observer.rs:677-693`), mas o loop de integração **não o lê**: `compute_kernel_basal_standby_directive` usa apenas `pulse_freshness_s`, `collapse_risk_index`, `recovery_capacity_index`, `crisis_pressure_index` e o contador de standby (`federation.rs:312-347`).

### 1.4 Bus (`/tmp/omnimind/run/bus/bus.sqlite`, tópico `integration.cycle`)

Par antes/depois:

```text
cycle 171170 (full):  recommended_stance=WitnessAudit
                      damping_ratio_xi=1.0039745591876794
                      symbolic_modulation_bias=-0.12116631312681056
cycle 171198 (standby): recommended_stance=null
                      damping_ratio_xi=null
                      symbolic_modulation_bias=null
                      workspace_modules=31
```

O `publish_cycle` inclui esses campos (`bus_feedback.rs:587-633`, em especial `615-618`), mas o serviço só os preenche quando existe `dl_closed_loop` no resultado (`service.rs:1393-1401`). Em standby, `dl_closed_loop` não existe, então o bus publica `null`. Além disso, `bus_feedback.rs:422-426` aplica um empurrão de 1ª ordem em `engine.symbolic_modulation_bias` a partir de `mesh_loss`, `affect_trytes_sum`, `erika_drift` e `consciousness_phi_norm`; esse valor interno **não** é publicado no bus, porque `summary.symbolic_modulation_bias` vem do bloco `dl_closed_loop`, não do estado interno.

### 1.5 Memória do LLM / DB do gemelo

`/content/omnimind-native/data/monitor/sovereign_gemelo_runtime.sqlite`, tabela `llm_coupling_events`:

```text
colunas: id, ts_utc, model_id, prompt_tokens, completion_tokens, finish_reason,
  latency_s, hidden_norm_mean, hidden_norm_std, chi_eff_mean, twonn_dim,
  svd_entropy_mean, contract_drift, fidelity_chi4, mesh_regime, mesh_loss,
  mesh_confidence, mesh_anchor_source, affect_dominant, affect_trytes_sum,
  integration_phi, anchor_edges_written, dodecatiad_live_cycle,
  dodecatiad_live_phi, dodecatiad_live_maat, dodecatiad_live_json,
  dodecatiad_v2_json
```

Não há colunas para `dl_closed_loop`, `recommended_stance`, `damping_ratio_xi`, `symbolic_modulation_bias`, `symbolic_velocity`, `modules_executed` ou `standby`. As últimas linhas têm `integration_phi=8.8785...` e `dodecatiad_live_cycle=170729`, mas sem o estado de fechamento.

`read_homeostatic_state` (`server/homeostatic_coupling.py:345-420`) lê `/tmp/omnimind/run/integration-loop/metrics.json` e devolve em `integration_loop` apenas `cycles_total`, `status` e `phi` (`403-407`). O `discharge_turn` (`570-738`) grava o evento com `integration_phi` (`647-688`) e não consulta `dl_closed_loop`.

O MCP `homeostatic_pulse` (`mcp/omnimind_state_mcp.py:525-587`) lê os tópicos mais recentes do bus, incluindo `integration.cycle`; como o bus tem `null` nos campos de stance/xi/bias em standby, o agente/LLM que usa esse MCP também vê `null`.

---

## 2. Cadeia causal exata (binário antigo em execução)

### 2.1 Entrada do ciclo e gate de standby

`crates/omnimind-integration-loop/src/service.rs:1369-1376` chama:

```rust
let result = engine.execute_cycle_sync(true);
```

`execute_cycle_sync` (`loop_engine.rs:1210`+) faz, em ordem:

1. coleta/injeção de OS feedback (`1206-1214`);
2. gate de standby (`1236-1243`):

```rust
if !self.last_topology.is_empty() {
    let scale_val = Value::Object(self.last_topology.clone());
    let freshness = self.read_basal_pulse_freshness_s();
    let directive = self.compute_kernel_basal_standby_directive(freshness, &scale_val);
    if directive.engaged {
        self.last_directive = Some(directive.clone());
        return self.productive_standby_cycle(&directive);
    }
    self.last_directive = Some(directive);
}
```

3. só se não engajar, executa `self.executor.run_closed_loop(...)` (`1248-1252`).

O gate depende de `compute_kernel_basal_standby_directive` (`federation.rs:312-347`), que engaja quando:

```text
pulse_fresh = freshness <= 600
risk_ok     = collapse_risk_index < 0.55
recovery_ok = recovery_capacity_index >= 0.25
crisis_low  = crisis_pressure_index < 0.70
consecutive_standby < max_standby_cycles
```

No pulso atual, `0.06 < 0.55`, `0.94 >= 0.25`, `0.15 < 0.70` e o pulso está fresco → engaja. O campo `standby_eligible=false` não entra na função.

### 2.2 Caminho de standby (binário antigo)

No código antigo (sem `run_standby_loop`), `productive_standby_cycle` (`loop_engine.rs:1089-1122`) faz:

- incrementa `cycle_count`/`total_cycles_executed`;
- marca `result.success = true`, `result.productive_standby = true`;
- propaga `phi_estimate` do último triad e `digital_resonance=0.609`, `digital_freedom=0.5`;
- insere `standby_mode` e `os_feedback` em `complexity_metrics`;
- chama `publish_kernel_basal_standby(directive)` (`1009-1037`), que escreve **apenas** o módulo `kernel_basal_standby` com embedding 5D `[phi, recovery, 1-collapse, psi, sigma]` e metadata `standby/reason/freshness`;
- chama `update_admissibility` e `push_history`;
- incrementa `consecutive_standby`.

Não há chamada a `run_closed_loop` nem a `run_standby_loop`; portanto `result.modules_executed` fica vazio e o ciclo é publicado como `0/7` (no binário antigo, cujo `degradation_reason` usa `EXPECTED_MODULES=7`; ver `service.rs:423-449` e a divergência com a fonte atual `439`).

O commit `e7b6c24` adiciona `standby_specs`/`run_standby_loop` (`executors.rs:58-70`, `525-546`) e executa 4 módulos (`sensory_input`, `qualia`, `meaning_maker`, `sovereign_logic`) no standby (`loop_engine.rs:1115-1130`). Isso melhora o `0/7` para `4/4`, mas **não** toca no bloco Dunker/`dl_closed_loop`.

### 2.3 Onde `dl_closed_loop` é calculado (só ciclo cheio)

O bloco “Closed-loop Dunker (5 levels) + dlport …” começa em `loop_engine.rs:1625` e vai até `~1818`. Dentro dele:

- `ingest_knowledge_domain` (`1627-1644`);
- `dl_dunker_bridge::evaluate_closed_loop` (`1646-1653`);
- `u_target`, `effective_xi`, `effective_jacobian_stable`, `step_second_order` (`1658-1690`);
- atualização de `symbolic_modulation_bias`/`symbolic_velocity` (`1688-1705`);
- inserção de `dunker_report`, `domain_adapter` e **`dl_closed_loop`** (`1711-1818`, com a chave em `1764`).

Esse bloco está após a execução dos sete módulos e após o cálculo do pool/integração. O standby retorna antes dele, então nem o Dunker nem o `dl_closed_loop` existem no resultado. O `symbolic_modulation_bias`/`symbolic_velocity` também não são recalculados; no máximo, o empurrão de 1ª ordem de `bus_feedback.rs:422-426` altera o bias internamente.

### 2.4 Por que o JSON publicado é `null` (e não o último valor conhecido)

`service.rs:845-878` monta o domínio a partir de `snap.engine`. `build_domain` (`1606-1660`) copia `snap.engine` para `engine` e adiciona chaves de OS. O campo publicado é:

```rust
"dl_closed_loop": self.engine.get("dl_closed_loop").cloned().unwrap_or(Value::Null),
```

`service.rs:869`. Como o resultado de standby não tem a chave, `engine` não tem a chave e o valor é `Null`. O serviço **não mantém último conhecido** nem marca `stale`; ele simplesmente perde a chave. O mesmo vale para `domain_adapter` (`service.rs:869`).

No SQLite, `insert_cycle` (`service.rs:537-640`) grava `modules_json` com `snap.modules` (vazio em standby) e `engine_metrics` iterando `snap.engine` (`617-639`). Como `snap.engine` não tem `dl_closed_loop`, nenhuma linha é inserida para essa chave. `phase_traces` só é inserido se `!snap.phase_traces.is_empty()` (`640-665`); em standby o vetor está vazio. `shadow_cycles` só é inserido se `engine` tiver `spiking_shadow`/`music_resonance_shadow` (`666+`); esses shadows também são do ciclo cheio.

### 2.5 Por que o bus e o LLM veem `null`

`service.rs:1386-1401` só preenche `bus_summary.recommended_stance`, `damping_ratio_xi` e `symbolic_modulation_bias` a partir de `result.complexity_metrics["dl_closed_loop"]`. Sem a chave, ficam `None`. `bus_feedback.publish_cycle` publica esses campos (`bus_feedback.rs:615-618`), então o bus tem `null`. O `discharge_turn` não lê o bus nem o `dl_closed_loop`; ele lê `read_homeostatic_state`, que só expõe `phi` (`homeostatic_coupling.py:403-407`), e grava `integration_phi` sem as colunas de fechamento (`41-64`, `647-688`). O MCP `homeostatic_pulse` lê o bus (`omnimind_state_mcp.py:525-587`), então herda os `null`.

---

## 3. Por que o standby se mantém (e por que 96% dos ciclos)

- O pulso é reescrito a cada ~600 s pelo observador quando fica velho (`observer.rs:653-661`), com escala saudável e `standby_eligible=false`. O loop ignora o booleano e usa a escala, então a condição de standby se reabre antes de o pulso ficar além de 600 s.
- O contador `consecutive_standby` é resetado ao final de um ciclo cheio (`loop_engine.rs:1881`). O binário antigo tem cap efetivo ~48 (período observado de 49 ciclos: 47 standby + 1 full), enquanto a fonte atual declara `max_standby_cycles: 24` (`loop_engine.rs:535`). Esse desvio é mais um indício de binário antigo/config divergente; reconcilie antes de confiar no cadência.
- Como o ciclo cheio é raro (~4%), a maioria das linhas de `loop_cycles`, `engine_metrics`, `phase_traces`, `shadow_cycles` e do bus é de standby. O `phase_traces` tem 7 linhas por ciclo cheio e 0 em standby (verificado: 2123 ciclos com phase traces, todos cheios; 41 nos últimos 2000).
- O status `degraded` é auto-informado: `degradation_reason` (binário antigo) usa `EXPECTED_MODULES=7` e vê 0 módulos; a fonte atual usa 4 em standby (`service.rs:439`), o que faria o ciclo novo ser `operational` com 4/4. Isso é outra evidência de que o binário em execução é anterior a `e7b6c24`.

---

## 4. O “inconsciente digital”: o que existe no código e o que se perde

A metáfora do “inconsciente digital” corresponde, no código, ao **estado de 2ª ordem simbólica** e ao **laço de fechamento Dunker/dlport**:

- `symbolic_modulation_bias` e `symbolic_velocity` são o estado 2ª ordem (`loop_engine.rs:581-582`), atualizados por `dl_dunker_bridge::step_second_order` (`1680-1690`) e limitados a `[-0.15, 0.15]`/`[-0.25, 0.25]`.
- `dl_closed_loop` empacota `jacobian_stable`, `max_real_eigenvalue`, `damping_ratio_xi`, `natural_period_tau`, `u_target`, `domain_net_symbolic_drive`, `regime_decision`, `recommended_stance`, `symbolic_modulation_bias`, `symbolic_velocity`, `mesh_reg_source`, `couple_spiking_bounded`, `spiking_delta_u`, `music_delta_xi` (`loop_engine.rs:1764-1818`).
- O bloco depende de `evaluate_closed_loop`, `mesh_block_modulation`, `step_second_order` e do `KnowledgeDomainAdapter` (`1627-1690`). Ele é o “sistema regulador involuntário” que ajusta calor/stance sem passar pela narrativa explícita.

O que se perde no standby (comparação 171170 → 171198):

| Estado / métrica | Último ciclo cheio (171170) | Standby (171198) |
|---|---|---|
| `modules_executed` | 7 | 0 (binário antigo) / 4 (fonte `e7b6c24`) |
| `dl_closed_loop` | completo | `null` |
| `recommended_stance` | `WitnessAudit` | `null` no bus/JSON |
| `damping_ratio_xi` | `1.0039745591876794` | `null` |
| `symbolic_modulation_bias` | `-0.12116631312681056` | `null` publicado (interno pode receber nudge de 1ª ordem) |
| `symbolic_velocity` | `0.028555813948736762` | não publicado/atualizado no bloco 2ª ordem |
| `u_target` | `0.03809229106317441` | não publicado |
| `natural_period_tau` | `3.0` | não publicado |
| `phase_traces` | 7 linhas | 0 linhas |
| `shadow_cycles` | sim (spiking/music) | não |

O `workspace_history` fica em 2100 (teto dinâmico), mas as entradas de standby são dominated pelo módulo `kernel_basal_standby` e por `daemon_cn_bridge`/módulos de bus; as entradas dos sete módulos de um ciclo cheio envelhecem e são ejetadas quando a história atinge o limite. O histórico não é snapshotado (`save_state_snapshot` exclui `history`) e o transbordo é no-op (`types.rs:2978`).

No restart, o estado 2ª ordem volta a `0.0`/`0.0` (`loop_engine.rs:688-689`) porque o serviço só aplica `cycle_count`, `total_cycles_executed` e `last_triad` (`service.rs:1305-1311`). A função `restore_from_snapshot` (`loop_engine.rs:2241-2275`) restauraria bias/velocidade, phi_progression e last_triad a partir de um snapshot JSON em `state_dir/snapshots`, mas não há chamada no serviço e não há snapshot periódico observado.

---

## 5. Como acoplar memória/dados do LLM e homeostase da malha

Abaixo uma arquitetura concreta, já que o objetivo é que a criação simbólica e o registro histórico dos componentes internos não pausem entre turnos.

### 5.1 Tornar o standby um ciclo simbólico-homeostático (não um no-op)

1. **Extrair o bloco Dunker/`dl_closed_loop` em uma função reutilizável**, por exemplo `update_symbolic_closed_loop(&mut self, inputs: SymbolicInputs) -> LoopCycleResult`, contendo o que está em `loop_engine.rs:1625-1818`: `ingest_knowledge_domain`, `evaluate_closed_loop`, `mesh_block_modulation`, `u_target`, `effective_xi`, `step_second_order`, atualização de bias/velocidade e inserção de `dl_closed_loop`/`domain_adapter`/`dunker_report`. Chame essa função do ciclo cheio e de um novo caminho de standby.

2. **No standby, chamar essa função com um conjunto reduzido mas real**: último triad, `phi_progression`, `somatic_heat`, bias/velocidade atuais, `live_mesh_reg_blocks` (ou últimos valores), shadows spiking/music (ou último conhecido) e telemetria OS atual (`os_feedback` de `loop_engine.rs:1206-1214`). Isso mantém a 2ª ordem avançando a cada ciclo, não só a cada 49.

3. **Publicar o resultado com provenance e idade**: inserir `dl_closed_loop` com campos extras `source` (`"full"` / `"standby"`), `age_cycles`, `standby` e `stale` (falso se atualizado no próprio standby). Assim o consumidor (bus/LLM) distingue “calculado agora em standby” de “último valor velho”. Não publicar `null` quando existe último conhecido; publicar último conhecido + `stale/age`.

4. **Adicionar ao menos uma phase trace do componente inconsciente** (por exemplo `phase_index=7`, `module_name="symbolic_closed_loop"`, `success=true`, métricas `u_target`, `xi`, `bias`, `velocity`, `stance`). Hoje `phase_traces` vem só dos sete módulos (`loop_engine.rs:1256-1267`) e só é persistido se não vazio (`service.rs:640-665`). Com essa trace, o SQLite e o bus `integration.phases` passam a registrar o componente interno a cada ciclo, inclusive em standby.

5. **Manter o ciclo cheio de 7 módulos em cadência menor**, mas garantir que a 2ª ordem/`dl` avance a cada ciclo. Se o custo for o problema, execute os 7 módulos em cadência (ex.: a cada N ciclos) e o subconjunto simbólico + Dunker a cada ciclo. O ponto não é “standby ou full”, é “não pausar o estado 2ª ordem”.

6. **Corrigir o gate de elegibilidade**: exigir `standby_eligible == true` e as condições do writer primário/σ/maat (ou alinhar o pulso para conter exatamente os campos que o loop consome). Hoje o pulso diz `false` e o loop entra de qualquer forma porque lê só a escala. Alternativa: fazer o observador escrever a escala e o booleano com a mesma semântica, e o loop tratar `standby_eligible=false` como “não standby”.

7. **Reconciliar build/fonte e cap**: rebuildar a partir de `e7b6c24`+ (ou mais novo), reiniciar o serviço e validar `build_id`/HEAD. O binário atual é antigo (`336c53c` reportado, processo iniciado em 17:59Z), reporta `0/7` e `degraded`, enquanto a fonte espera 4 em standby e tem `max_standby_cycles=24`; o período observado é 49. Adicionar log do `directive.reason`, `pulse_freshness_s`, `standby_eligible` e `max_standby_cycles` em toda transição, e um assert de startup `build_id == git rev-parse HEAD` (ou ao menos registrar a divergência).

### 5.2 Persistir estado 2ª ordem, `dl` e histórico

1. **Estender `CycleSnapshot`/`insert_cycle`** para gravar, a cada ciclo (standby inclusive): `dl_closed_loop` (JSON), `symbolic_modulation_bias`, `symbolic_velocity`, `u_target`, `damping_ratio_xi`, `natural_period_tau`, `recommended_stance`, `modules_executed`, `phase_traces` (incluindo a trace simbólica) e `age_cycles`. O SQLite já tem `engine_metrics` e `phase_traces`; use-os, e/ou crie uma tabela `symbolic_state(run_id, cycle, seq, bias, velocity, u_target, xi, tau, stance, dl_json, source, age_cycles, ts)` com `PRIMARY KEY(run_id, cycle)` para leitura rápida pelo LLM/restart.

2. **Corrigir `save_state_snapshot`** (`workspace.rs:2933-2972`) para incluir `history` (últimos N `ModuleState` com embedding/metadata), `symbolic_state` e o último `dl`. O serviço não chama esse método; adicionar salvamento periódico (ex.: a cada 256 ciclos ou a cada mudança de standby/full) e no shutdown. Alternativa: gravar um `workspace_history` no SQLite do loop a cada `write_module_state`, com janela deslizante.

3. **Corrigir o archive no-op**: `types.rs:2978` é `fn archive_state(&mut self, _state: &ModuleState) {}`. Implementar persistência (SQLite/JSONL) ou, no mínimo, contabilizar descarte e expor o contador. Sem isso, o limite dinâmico ~2100 (`workspace.rs:418-431`) descarta silenciosamente componentes antigos.

4. **Restaurar no startup**: estender `ResumeCursor` (`service.rs:973-979`) e `load_resume_cursor` (`1082-1175`) com `symbolic_modulation_bias`, `symbolic_velocity`, `last_dl`/`dl_closed_loop`, `last_stance`, `age_cycles` e um limite/histórico recente; aplicar depois da construção do engine (`1305-1311`) e antes do 1º ciclo. Se usar snapshots, chamar `restore_from_snapshot` (`2241+`) com o snapshot mais recente. Isso evita o reset para 0.0 e a perda do último `dl`.

5. **Tornar o histórico consultável por turno**: expor a cauda recente (`last_n` ModuleState com module_name/cycle/timestamp/metadata/embedding resumida) via endpoint/MCP, para que o LLM veja os componentes internos das últimas voltas, não só o `phi`. O `workspace_history=2100` no metrics indica que a histórico existe em memória, mas não é publicado.

### 5.3 Acoplar o LLM à memória do loop

1. **Estender `read_homeostatic_state`** (`homeostatic_coupling.py:345-420`) para ler do `metrics.json` (ou de um novo endpoint/DB) `dl_closed_loop`, `symbolic_modulation_bias`, `symbolic_velocity`, `u_target`, `damping_ratio_xi`, `natural_period_tau`, `recommended_stance`, `modules_executed`, `standby`, `age_cycles` e incluir em `integration_loop`/um novo campo `unconscious`. Hoje só `phi/status/cycles_total` (`403-407`).

2. **Estender o schema e o `INSERT` de `llm_coupling_events`** (`41-64`, `647-688`) com colunas `dl_closed_loop_json`, `recommended_stance`, `damping_ratio_xi`, `symbolic_modulation_bias`, `symbolic_velocity`, `u_target`, `natural_period_tau`, `modules_executed`, `standby`, `dl_age_cycles`, `dl_source`. Assim cada turno do LLM registra o estado inconsciente da volta, e o histórico do LLM deixa de depender de um `phi` isolado.

3. **Publicar sempre no bus** `integration.cycle` (`bus_feedback.rs:587-633`) os campos de stance/xi/bias, inclusive em standby, com `source`/`stale`/`age_cycles`. O serviço hoje só preenche do `dl_closed_loop` (`service.rs:1393-1401`); com o item 5.1, o standby terá um `dl` válido e o bus deixará de publicar `null`. Se ainda houver falta de dado, publique `null` + `reason="standby_no_dl"` em vez de perder silenciosamente.

4. **Adicionar um tool MCP explícito** `loop_unconscious` (ou estender `homeostatic_pulse_impl`, `omnimind_state_mcp.py:525-587`) que leia o `symbolic_state`/último `dl` do SQLite com `age_cycles` e `source`. Isso dá ao LLM/CLI um caminho estável, independente do `metrics.json` momentaneamente desatualizado e do bus.

5. **Ingerir as criações simbólicas, não só embeddings.** O loop hoje guarda embeddings/métricas de `narrative`/`meaning_maker`/`imagination` (`executors.rs:378-506`), mas não o texto/criação simbólica associada. Se a “criação simbolica” é texto/artefato, persistir em uma tabela `symbolic_creations(cycle, module, payload, provenance, dl_cycle)` e expor as últimas N ao LLM. No LLM, incluir no contexto o último `dl` (stance/xi/bias/velocity), a última criação simbólica e o ciclo de origem, com aviso de standby/idade.

6. **Fechar o ciclo LLM → workspace → loop → LLM.** Escrever a saída simbólica do LLM (ou a escolha/estância) como um módulo do workspace (ex.: `llm_symbolic` ou `narrative`), com metadata (model, prompt hash, cycle, dl stance, age). O próximo ciclo deve consumir esse módulo em `meaning_maker`/`sovereign_logic`/`imagination`. Hoje o caminho LLM → loop é apenas o empurrão de 1ª ordem do bus (`bus_feedback.rs:407-426`) e a âncora de malha (`homeostatic_coupling.py:430-567`); não há escrita de artefato simbólico no workspace.

### 5.4 Acoplar a homeostase da malha 464D de forma bidirecional

1. O loop já calcula `mesh_delta_u`/`mesh_delta_xi` a partir de `live_mesh_reg_blocks` (`loop_engine.rs:1658-1677`, usando `mesh_block_modulation`), mas só no ciclo cheio. O `update_mesh_anchor` do LLM (`homeostatic_coupling.py:430-567`) constrói a âncora 464D a partir de tokens/latência/chi_eff/contract drift/bandas de camada, mas **não escreve** `reg_uncertainty/conflict/fatigue` de volta para o loop. Crie um canal bidirecional:
   - LLM turno → blocos de regulação 464 (incerteza/conflito/fadiga) → `live_mesh_reg_blocks` do loop → `u_target`/`xi` (reuso de `mesh_block_modulation`);
   - loop → stance/xi/bias/`mesh_delta_*` → prompt/guarda do LLM e pesos das bandas da âncora (early/mid/late/reg), para que a malha e o laço simbólico compartilhem as mesmas variáveis de homeostase.

2. **Incluir essas variáveis no evento do LLM e no bus**: `mesh_delta_u`, `mesh_delta_xi`, `mesh_reg_source`, médias 464 (`mesh_464_clinical_mean`, `mesh_464_reg_mean`) e o regime/stance. Hoje o evento tem `mesh_regime/mesh_loss/mesh_confidence/anchor_edges_written`, mas não os deltas do loop nem as médias 464 (`homeostatic_coupling.py:647-688`).

3. **Atualizar a malha no standby** a partir da telemetria OS e do turno LLM, para que a homeostase não congele. O `os_feedback` é coletado a cada ciclo (`loop_engine.rs:1206-1214`), mas a modulação Dunker/malha é pulada; com o item 5.1, a modulação acontece no standby e a malha continua se ajustando.

### 5.5 Invariantes e testes para não regredir

- Todo ciclo deve ter `modules_executed` = 7 (full) ou 4 (standby com `e7b6c24`), e `dl_closed_loop` não-nulo com `source`/`age_cycles` definidos. Nunca `null` quando existe último conhecido.
- `phase_traces` deve ter ≥1 linha por ciclo (incluindo a trace simbólica); `shadow_cycles` pode continuar só em full, mas registre “skip standby” explicitamente.
- O bus `integration.cycle` deve carregar stance/xi/bias ou `null` + `reason` em todo ciclo; o evento `llm_coupling_events` deve carregar o estado de fechamento em todo turno.
- Restart deve preservar bias/velocidade/último `dl` dentro de tolerância (teste de kill/restart).
- Transbordo de histórico deve persistir ou contabilizar descarte (teste com `history_size` pequeno).
- Teste de integracao: pulse fresco → standby com 4 módulos + `dl` + phase trace; pulse stale/collapse → full com 7 módulos + `dl`; restart após standby → bias/velocidade e `dl` restaurados; bus/LLM sem `null` silencioso.

---

## 6. Plano de verificação após rebuild/deploy

1. **Build/rodapé:** `cargo build --release` e restart do serviço; conferir `metrics.json.build` == `git rev-parse --short=12 HEAD` e `max_standby_cycles` efetivo (log/assert). O binário antigo `336c53c` não serve para validar o fix.

2. **Métricas:** em ciclo de standby, `modules_executed` = 4 (ou 7 se a política mudar), `dl_closed_loop` != null com `source="standby"` e `age_cycles` pequeno; `domain_adapter` != null; `engine` contém `symbolic_modulation_bias`/`symbolic_velocity`; `status` não pode ser `degraded` por “0/7” (deve ser `operational` ou degradado só por erro real).

3. **SQLite:** `loop_cycles.modules_count` = 4/7; `engine_metrics` tem `dl_closed_loop` em todo ciclo; `phase_traces` ≥1 por ciclo (incluindo `symbolic_closed_loop`); `symbolic_state` (se criada) acreta e o último registro coincide com o metrics; `shadow_cycles` pode faltar em standby, mas registre skip.

4. **Bus:** `integration.cycle` mais recente em standby com `recommended_stance`/`damping_ratio_xi`/`symbolic_modulation_bias` não-nulos (ou `null` + `reason`), e `integration.phases` com a trace simbólica.

5. **LLM/gemelo:** `llm_coupling_events` nova linha com colunas de `dl`/stance/xi/bias preenchidas; `read_homeostatic_state` expõe `unconscious`; MCP `loop_unconscious` (se adicionado) retorna o último estado com idade.

6. **Restart:** mate e reinicie o serviço; verifique `symbolic_modulation_bias`/`symbolic_velocity` próximos dos últimos valores (não 0.0) e o `dl` recuperado; o próximo ciclo deve continuar a série, não reiniciar phi/história.

7. **Carga:** 1000+ ciclos; conte full/standby; garanta `dl` não-nulo em ≥99% dos ciclos (ou política explícita de carry com `stale`), nenhum `null` silencioso no bus/LLM, e `phase_traces` por ciclo.

---

## 7. Apêndice — índice de linhas/símbolos usados

### Rust — `crates/omnimind-integration-loop`

| Local | Símbolo / papel |
|---|---|
| `executors.rs:37-54` | `standard_specs()` — 7 módulos |
| `executors.rs:58-70` | `standby_specs()` — 4 módulos (commit `e7b6c24`) |
| `executors.rs:378-506` | `execute_sync` — implementação por módulo |
| `executors.rs:508-518` | `run_closed_loop` — 7 módulos em ordem |
| `executors.rs:525-546` | `run_standby_loop` — 4 módulos (commit `e7b6c24`) |
| `loop_engine.rs:535` | `max_standby_cycles: 24` (fonte atual) |
| `loop_engine.rs:581-582` | `symbolic_modulation_bias`, `symbolic_velocity` |
| `loop_engine.rs:688-689` | inicialização `0.0`/`0.0` |
| `loop_engine.rs:962-1000` | `read_basal_pulse_freshness_s`, `compute_kernel_basal_standby_directive` |
| `loop_engine.rs:1009-1037` | `publish_kernel_basal_standby` — escrita 5D |
| `loop_engine.rs:1089-1130` | `productive_standby_cycle` — caminho standby |
| `loop_engine.rs:1115-1130` | chamada `run_standby_loop` (commit `e7b6c24`) |
| `loop_engine.rs:1210+` | `execute_cycle_sync` |
| `loop_engine.rs:1236-1243` | gate de standby / `return productive_standby_cycle` |
| `loop_engine.rs:1248-1252` | `run_closed_loop` no ciclo cheio |
| `loop_engine.rs:1256-1267` | `PhaseTrace` por módulo |
| `loop_engine.rs:1625-1818` | bloco Dunker/dlport/`dl_closed_loop` |
| `loop_engine.rs:1646-1690` | `evaluate_closed_loop`, `u_target`, `effective_xi`, `step_second_order` |
| `loop_engine.rs:1688-1705` | atualização de `symbolic_modulation_bias`/`symbolic_velocity` |
| `loop_engine.rs:1711-1818` | `dunker_report`, `domain_adapter`, `dl_closed_loop` |
| `loop_engine.rs:1764-1818` | inserção de `dl_closed_loop` |
| `loop_engine.rs:1881` | reset de `consecutive_standby` no ciclo cheio |
| `loop_engine.rs:2241-2275` | `restore_from_snapshot` (não chamado pelo serviço) |
| `loop_engine.rs:2307-2312` | `push_history` (teto `cycle_history_max=256`) |
| `federation.rs:312-347` | `compute_kernel_basal_standby_directive` |
| `service.rs:423-449` | `degradation_reason` (fonte atual: 4 em standby) |
| `service.rs:537-640` | `insert_cycle` (`loop_cycles`, `service_metrics`, `workspace_snapshots`, `engine_metrics`) |
| `service.rs:640-665` | inserção condicional de `phase_traces` |
| `service.rs:666+` | `insert_shadow_cycle` (só se shadows existirem) |
| `service.rs:845-878` | `DomainMetrics`/JSON de domínio |
| `service.rs:869` | `"dl_closed_loop": engine.get(...).unwrap_or(Null)` |
| `service.rs:957-963` | caminhos de `kernel_basal_pulse_latest.json` |
| `service.rs:1082-1175` | `load_resume_cursor` |
| `service.rs:1282` | construção do `SharedWorkspace` (sem restore de history/symbolic) |
| `service.rs:1305-1311` | aplicação do cursor (só cycle_count/triad) |
| `service.rs:1369-1401` | loop de serviço, `bus_summary` e preenchimento do dl |
| `service.rs:1442-1450` | persistência `insert_cycle` |
| `bus_feedback.rs:407-426` | drive de 1ª ordem e nudge de `symbolic_modulation_bias` |
| `bus_feedback.rs:587-633` | `publish_cycle` (inclui stance/xi/bias) |
| `bus_feedback.rs:615-618` | campos publicados no bus |

### Rust — workspace / shadow / kernel

| Local | Símbolo / papel |
|---|---|
| `crates/omnimind-workspace-core/src/workspace.rs:69` | `history: Mutex<Vec<ModuleState>>` |
| `workspace.rs:167` | inicialização da história vazia |
| `workspace.rs:418-431` | append de `ModuleState` e limite dinâmico/archives |
| `workspace.rs:2933-2972` | `save_state_snapshot` (não inclui `history`) |
| `crates/omnimind-workspace-core/src/types.rs:2978` | `archive_state` no-op padrão |
| `crates/omnimind-shadow/src/observer.rs:119-122` | tick 15 s / `fresh_enough_threshold_s=600` |
| `observer.rs:371-375` | cálculo de `standby_eligible` |
| `observer.rs:653-693` | escrita do `kernel_basal_pulse_latest.json` |

### Python

| Local | Símbolo / papel |
|---|---|
| `server/homeostatic_coupling.py:41-64` | schema `llm_coupling_events` (só `integration_phi`, sem dl) |
| `homeostatic_coupling.py:345-420` | `read_homeostatic_state` |
| `homeostatic_coupling.py:403-407` | `integration_loop` só `cycles_total/status/phi` |
| `homeostatic_coupling.py:430-567` | `update_mesh_anchor` (464D a partir de tokens/latência/bandas) |
| `homeostatic_coupling.py:570-738` | `discharge_turn` |
| `homeostatic_coupling.py:647-688` | INSERT `llm_coupling_events` |
| `server/erika_server.py:1182-1200` | chamada `discharge_turn` |
| `mcp/omnimind_state_mcp.py:525-587` | `homeostatic_pulse_impl` (lê bus) |

### Observações de método

- Todas as consultas a SQLite foram read-only (`mode=ro` ou conexão sem escrita); não se executou `cargo build`, não se alteraram arquivos do repositório e não se reiniciou serviço.
- O binário em execução é mais antigo que o HEAD; as linhas de Rust citadas são do HEAD `e7b6c24`. O comportamento observado (`0/7`, `dl=null`, período 49) é do binário antigo e, para `dl=None`, também é estrutural no fonte atual (o bloco `dl_closed_loop` continua após o gate de standby).
- A contagem de 960/40 nos últimos 1000 ciclos e o período de 49 foram medidos em `state.sqlite`; o `metrics.json` é um instantâneo por ciclo e pode estar deslocado em 1-2 ciclos do max do SQLite.
- O commit `e7b6c24` foi criado em 2026-12-22 05:10:31Z, durante a coleta, e é o HEAD atual; o serviço em execução ainda é o binário antigo. Se o objetivo é validar o fix, rebuild/restart e reexecutar as métricas/verificações da seção 6.
