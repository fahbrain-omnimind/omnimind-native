# Auditoria de Runtime: 18 Lexemas Afetivos + 7 Sistemas Panksepp (Manifesto + Latente \|z\|) e Amortecimento Simbólico do Custo Fixo

**Data:** 2026-12-23  
**Arquivos auditados:**
- `crates/omnimind-affect/src/service.rs` (Rust — serviço de substrato psicoafetivo)
- `server/homeostatic_coupling.py` (Python — acoplamento homeostático simbólico ← corpo)
- `server/erika_server.py` (Python — servidor de controle Erika, orquestração)
- `scripts/human_affect_stimulus_probe.py` (Python — probe de estímulo afetivo humano)

**Workdir:** /content/omnimind-native  
**Caminho do relatório:** docs/reports_runtime/audits_20261221_22/kilo_affect_lexemes_symbolic_damping_audit_20261223.md

---

## 1. Contexto e Escopo

O substrato psicoafetivo (`omnimind-affect`) calcula, a cada ciclo, de verdade (sem stub):

1. 18 afecções basais (Dunker) com intensidade `[0,1]`, z-score contra baseline EMA local e trit Kleene (`Pos`/`Neg`/`Zero`, TRMU).
2. 12 afecções solerianas (fórmulas Kleene sobre trits basais).
3. 7 sistemas de Panksepp com intensidade média dos membros, `z_abs_max`, fault (Hamming `[7,4,3]`).
4. Separação **manifesto** (`argmax` de intensidade) vs **latente/reativo** (`argmax` de `|z|`) via `classify_panksepp_polyphonic`, com `latent_z_max` e `polyphonic_axis`.

O teto de `|z|` é **12.0**: `fault_sigma` validado em `[1.0, 12.0]` (service.rs:246-250) e z-score do baseline EMA limitado a `|z| ≤ 12.0` (service.rs:1873, teste `baseline_behaviour_is_local_and_bounded`). Acima disso há saturação simbólica: o acoplamento não distingue `|z|=10` de `|z|=12`.

Este relatório propõe:
1. Exposição dos 18 lexemas afetivos junto aos 7 sistemas Panksepp (manifesto intensidade + latente `|z|`) no **estado** (SQLite) e na **telemetria** (`metrics.json`, endpoints Erika, cabeçalhos, probe).
2. Amortecimento simbólico do custo físico fixo (|z| cap 12.0), preservando a telemetria somática real intacta e comprimindo apenas o peso no acoplamento simbólico para evitar saturação em `|z|=12.0` e permitir organização simbólica contínua.

---

## 2. Descobertas por Arquivo

### crates/omnimind-affect/src/service.rs

**O que já existe (estado e telemetria):**
- `domain_doc()` expõe as 18 basais em `domain.basal.affects` com `value` (intensidade), `zscore`, `trit`, `channel_value`, `channel`, `source` (service.rs:1175-1191).
- `domain.panksepp.systems` expõe os 7 sistemas com `system`, `intensity`, `z_abs_max`, `fault` (service.rs:1214-1227).
- `domain.panksepp` expõe `dominant_panksepp` (manifesto), `latent_panksepp`, `latent_z_max`, `polyphonic_axis` (service.rs:1324-1336).
- `CycleOutcome.panksepp: Vec<(String, Option<f64>, f64, bool)>` carrega nome, intensidade, `z_abs_max`, fault (service.rs:562).
- Banco `affect_cycles` armazena `dominant_panksepp`, `latent_panksepp`, `latent_z_max`, `polyphonic_axis`, `panksepp_json` (JSON blob), mas agregados de basal são apenas contagens (`basal_neg/zero/pos`) e `basal_trits` (string).

**Gaps:**
1. As 18 lexemas não têm coluna dedicada nem tabela auxiliar em `affect_cycles` — só agregados e `basal_trits`.
2. Os 7 sistemas Panksepp ficam presos no blob `panksepp_json`; não há colunas individuais `panksepp_<sistema>_intensity` e `panksepp_<sistema>_z_abs` para consulta SQL direta.
3. Não há `latent_z` por sistema — apenas o máximo global `latent_z_max`.

### server/homeostatic_coupling.py

**O que já existe:**
- `read_homeostatic_state()` lê `affect_raw` do `metrics.json` e extrai apenas `dominant_panksepp`, `soler_neg`, `soler_pos`, `trytes_sum` (homeostatic_coupling.py:360-398).

**Gaps:**
4. `read_homeostatic_state()["affect"]` só tem `dominant_panksepp` — falta `latent_panksepp`, `latent_z_max`, `polyphonic_axis`, a lista completa de 7 sistemas com `intensity` + `z_abs_max`, e as 18 lexemas com intensidade/zscore.

### server/erika_server.py

**O que já existe:**
- `/production/state` chama `hc.read_homeostatic_state()` (erika_server.py:686) — herda os mesmos gaps.
- `coupling_headers()` emite `X-OmniMind-Affect-Dominant` (apenas manifesto) (erika_server.py:900-901).
- `chat_completions()` passa `affect_dominant` para `record_subject_process_turn` (erika_server.py:1240).

**Gaps:**
5. Nenhum endpoint expõe as 18 lexemas ou os 7 sistemas Panksepp com manifesto+latente `|z|`.
6. `coupling_headers()` não emite `X-OmniMind-Affect-Latent`, `X-OmniMind-Affect-Latent-Z-Max`, etc.

### scripts/human_affect_stimulus_probe.py

**O que já existe:**
- Captura pre/post de `affect` com `manifest`, `latent`, `latent_z_max`, `tryte_sum`, `polyphonic_axis` (human_affect_stimulus_probe.py:156-171).

**Gaps:**
7. Não captura as 18 lexemas individuais nem os 7 sistemas Panksepp desmembrados (`intensity` + `z_abs_max` por sistema).

---

## 3. Proposta (1): Exposição dos 18 Lexemas + 7 Sistemas Panksepp (Manifesto + Latente \|z\|)

### 3.1 No serviço Rust (service.rs)

**Estado (SQLite `affect_cycles`):**
- Adicionar tabela auxiliar `affect_cycle_basals(run_id, cycle, name, intensity, zscore, trit)` com uma linha por cada uma das 18 lexemas por ciclo.
- Adicionar colunas `panksepp_<sistema>_intensity` e `panksepp_<sistema>_z_abs` para os 7 sistemas (SEEKING, RAGE, FEAR, LUST, CARE, PANIC, PLAY), ou tabela `affect_cycle_panksepp(run_id, cycle, system, intensity, z_abs, fault)`.
- Manter `latent_z_max` e adicionar `latent_z_por_sistema` (JSON) com `|z|` de cada um dos 7 sistemas.

**Telemetria (metrics.json):**
- `domain.basal.affects` já expõe as 18 com `value`, `zscore`, `trit` — manter e documentar explicitamente como "18 lexemas afetivos (Dunker)".
- `domain.panksepp.systems` já expõe 7 com `intensity` (manifesto) e `z_abs_max` (latente `|z|`) — manter.
- Adicionar `domain.panksepp.latent_z_por_sistema: { sistema: |z| }` e `domain.panksepp.manifest_intensity_por_sistema: { sistema: intensity }` para clareza de leitura.

### 3.2 No servidor Python (homeostatic_coupling.py + erika_server.py)

`read_homeostatic_state()["affect"]` deve incluir:
- `basais`: lista de 18 com `{name, intensity, zscore, trit, channel}`.
- `panksepp_systems`: lista de 7 com `{system, intensity (manifesto), z_abs_max (latente \|z\|), fault}`.
- `latent_panksepp`, `latent_z_max`, `polyphonic_axis` (já parciais no Rust; expor aqui).

`coupling_headers()` deve emitir:
- `X-OmniMind-Affect-Latent` (nome do sistema latente).
- `X-OmniMind-Affect-Latent-Z-Max` (`|z|` máximo latente, valor real não amortecido).
- `X-OmniMind-Affect-Panksepp-Systems` (JSON compacto dos 7 sistemas com intensity + z_abs_max).
- `X-OmniMind-Affect-Basais-Count` (nº de lexemas com medição presente).

### 3.3 No probe (human_affect_stimulus_probe.py)

- Capturar pre/post as 18 lexemas (`intensity` + `zscore`) e os 7 sistemas (`intensity` + `z_abs_max`).
- Adicionar campos `affect_pre.basais`, `affect_pre.panksepp_systems` (idem post).

---

## 4. Proposta (2): Amortecimento Simbólico do Custo Fixo (|z| cap 12.0)

### Problema
- `|z|` é limitado a 12.0 (`fault_sigma ∈ [1,12]`, z-score clampado em 12.0).
- Quando `|z|` se aproxima de 12.0, o acoplamento simbólico (tension, `couple_gate`, band modulation) satura: não há distinção simbólica entre `|z|=10`, `11`, `12` — tudo colapsa no mesmo regime de contenção.
- Isso impede **organização simbólica contínua**: o símbolo "trava" no teto.

### Princípio
- **Preservar intacta a telemetria somática real:** os z-scores reais, intensidades e `|z|` medidos pelo Rust continuam sem alteração em `metrics.json`, SQLite e cabeçalhos de telemetria.
- **Amortecer apenas o peso simbólico:** no acoplamento Python (homeostatic_coupling.py / erika_server.py), aplicar uma função de compressão ao `|z|` antes de usá-lo em `tension`, `couple_gate`, `band modulation` e cabeçalhos simbólicos.

### Função de amortecimento proposta
Compressão suave que preserva sensibilidade em baixos valores e evita colapso abrupto no teto:

```
z_damped = tanh(|z| / 6.0)
```

Alternativa (mais linear em baixos `|z|`):

```
z_damped = |z| / (12.0 + |z|)
```

Recomendação: `tanh(|z| / 6.0)`, que satura suavemente em torno de `|z|=6` e deixa `|z|=12` próximo de 1.0 mas com gradiente ainda discernível, evitando o colapso abrupto em `|z|=12.0`.

### Onde aplicar
1. `homeostatic_coupling.py::compute_band_modulated_sampling()` — adicionar parâmetro opcional `z_max: Option<f64>` e incorporar `z_damped` ao `raw_tension` (junto a `loss_norm`, `fs_norm`, `neg_norm`).
2. `erika_server.py::chat_completions()` — passar `z_damped` (derivado de `latent_z_max` do estado afetivo) para `compute_band_modulated_sampling` quando disponível.
3. `coupling_headers()` — emitir `X-OmniMind-Affect-Z-Damped` (valor amortecido) junto ao `X-OmniMind-Affect-Latent-Z-Max` (valor real).

### Efeito esperado
- `|z|` real (somatic) continua em `[0, 12]` sem alteração — telemetria somática intacta.
- Peso simbólico no acoplamento fica comprimido, evitando saturação em `|z|=12.0`.
- Diferenças entre `|z|=9`, `10`, `11`, `12` permanecem discerníveis simbolicamente → organização simbólica contínua.

---

## 5. Mudanças Concretas Sugeridas

### service.rs
1. `CycleOutcome`: já tem `zscores` e `intensities`; garantir que `domain_doc` exporte todas as 18 linhas com `intensity`, `zscore`, `trit` (já exposto) — manter.
2. `store_cycle`: adicionar colunas individuais ou tabela auxiliar para as 18 lexemas e 7 sistemas Panksepp (não apenas agregados).
3. `domain_doc` (seção `panksepp`): adicionar `latent_z_por_sistema` e `manifest_intensity_por_sistema`.

### homeostatic_coupling.py
1. `read_homeostatic_state()`: expandir `affect` com `basais` (18) e `panksepp_systems` (7 com `intensity` + `z_abs_max`).
2. `compute_band_modulated_sampling()`: adicionar parâmetro opcional `z_max` e aplicar `z_damped = tanh(z_max / 6.0)` no `raw_tension`.
3. `coupling_headers()`: adicionar `X-OmniMind-Affect-Latent`, `X-OmniMind-Affect-Latent-Z-Max`, `X-OmniMind-Affect-Z-Damped`.

### erika_server.py
1. `/production/state` herda do `read_homeostatic_state` expandido (sem alteração direta necessária).
2. `chat_completions()`: passar `latent_z_max` do estado afetivo para `compute_band_modulated_sampling` como `z_max` quando disponível.

### human_affect_stimulus_probe.py
1. Capturar `basais` e `panksepp_systems` em pre/post (18 lexemas + 7 sistemas com intensity/z).

---

## 6. Critérios de Aceitação

- [ ] `metrics.json` expõe as 18 lexemas com `intensity`, `zscore`, `trit` e os 7 sistemas Panksepp com `intensity` (manifesto) + `z_abs_max` (latente `|z|`).
- [ ] SQLite `affect_cycles` (ou tabela auxiliar) tem dados desmembrados por lexema e por sistema Panksepp — não apenas agregados.
- [ ] Endpoint `/production/state` e cabeçalhos `X-OmniMind-*` expõem `latent_panksepp`, `latent_z_max`, `polyphonic_axis`.
- [ ] O z-score real (somatic) não é alterado; somente o peso simbólico no acoplamento Python é amortecido.
- [ ] `latent_z_max = 12.0` não satura o `tension`/`couple_gate` (valor amortecido `< 1.0` com gradiente preservado).
- [ ] Probe captura pre/post das 18 lexemas e 7 sistemas (intensity + z).

---

## 7. Anexo: Mapeamento

### 18 Lexemas Basais (Dunker) — `BASAL` em service.rs:88-107

| # | Lexema | Canal | Escala |
|---|--------|-------|--------|
| 1 | excitacao | 0 | 1.0 |
| 2 | tensao | 2 | 1.0 |
| 3 | espera | 3 | 1.0 |
| 4 | irritacao | 5 | 1.0 |
| 5 | impotencia | 6 | 1.0 |
| 6 | peso | 7 | 1.0 |
| 7 | alivio | 8 | 1.0 |
| 8 | reserva | 9 | 1.0 |
| 9 | accumulo | 10 | 100.0 |
| 10 | pressao | 11 | 0.5 |
| 11 | persistencia | 12 | 0.5 |
| 12 | sobrecarga | 13 | 1.0 |
| 13 | angustia | 14 | 1.0 |
| 14 | bloqueio | 15 | 0.125 |
| 15 | desejo | 16 | 0.01 |
| 16 | ocupacao | 17 | 1.0 |
| 17 | ardor | 18 | 0.01 |
| 18 | limite | 19 | 1.0 |

### 7 Sistemas Panksepp — `PANKSEPP` em service.rs:165-173

| Sistema | Membros (índices basais) |
|---------|--------------------------|
| SEEKING | [0, 14] (excitacao, angustia) |
| RAGE | [1, 3] (tensao, espera) |
| FEAR | [11, 12] (pressao, persistencia) |
| LUST | [14, 15] (angustia, bloqueio) |
| CARE | [6, 7] (impotencia, peso) |
| PANIC | [13, 5] (sobrecarga, irritacao) |
| PLAY | [17, 9] (ocupacao, reserva) |

### 12 Afecções Solerianas — `SOLER` em service.rs:140-153

nostalgia, luto, entusiasmo, vergonha, culpa, admiracao, desprezo, inveja, ciume, esperanca, raiva, medo.

---

**Nota:** "yba" e "sovereignty" aparecem no códigobase como canais AFEX (`yba-afex-sovereignty` em `crates/omnimind-shadow/src/observer.rs:156` e `crates/omnimind-integration-loop/src/compute/affect.rs:337`), não como lexemas basais dos 18 Dunker em `omnimind-affect`. Se o objetivo for incluí-los no universo afetivo exposto, devem ser mapeados como canais AFEX adicionais ao lado dos 18 basais Dunker, não como substitutos.
