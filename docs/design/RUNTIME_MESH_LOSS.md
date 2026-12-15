# Contrato de loss e falso self da malha (`omnimind-mesh`)

Porte do contrato de loss/falso self do kilombo
(`src/cognitive/psychoanalytic_mesh.py`) para o serviço nativo
`omnimind-mesh-service`. Corrige o P0 do mapa do sistema
(`docs/design/PSYCHOANALYTIC_SYSTEM_MAP.md` §7, item 4): o kilombo podia publicar
`false_self_dominance = 1.000.000`, `loss_val = 99.999,8` e ainda assim
`regime = "estavel"`.

O contrato vale **por ciclo** e é calculado do `StructuredState` que o ciclo
realmente evoluiu a partir da telemetria da máquina — sem baseline, sem dado
do i5, sem valor inventado.

## 1. Fórmulas (kilombo → Rust)

### 1.1 Normalização do loss

Kilombo (`create_module_contract`):

```python
loss_normalized = min(1.0, max(0.0, loss_local / (loss_max + 1e-12)))
```

Rust (`loss::normalize_loss`): idêntico, com *fail-closed* — `loss_local` ou
`loss_max` não finitos, ou `loss_max <= 0`, retornam `1.0` (um loss que não
pode ser medido nunca vira “estável”).

`loss_local` do ciclo é a soma ponderada de dez componentes clínicos em
`[0,1]`:

| componente | origem no estado | peso |
|---|---|---|
| `freud` | `mean_abs(z_F)` (64) | 0.15 |
| `ferenczi` | `1 − mean(conectividade)` (clivagem) | 0.10 |
| `klein` | `klein_anxiety` | 0.15 |
| `winnicott` | `mean_abs(s_false)` (32) | 0.15 |
| `dolto` | `mean_abs(z_D)` (64) | 0.10 |
| `lacan` | `1 − max(ponteiro)` (falta) | 0.10 |
| `groddeck` | `tensão somática / 1.5` | 0.10 |
| `nasio_pain` | `mean_abs(z_N)` (32) | 0.10 |
| `nasio_rev` | `mean_abs(z_R)` (32) | 0.05 |
| `regulatory` | média dos 6 blocos meta/alarme | 0.30 |

`loss_max = Σ pesos = 1.30` (constante `loss::LOSS_MAX`). Como cada
componente está em `[0,1]`, `loss_local ∈ [0, 1.30]` por construção e
`loss_normalized ∈ [0,1]` sempre. Os pesos são exatamente os do kilombo
(F .15, Fe .10, K .15, W .15, D .10, L .10, G .10, N .10, R .05 e os seis
regulatórios .05 cada, agregados em .30).

### 1.2 Parcelas do loss consolidado

```text
loss_val = 0.5·[clivagem Ferenczi] + 0.1·max(0, dominance − 2.0)
loss_inv = max(n2_dev, r2_dev, c_fixed_point)          # contratos de bloco
loss_total = clamp(0.7·loss_normalized
                 + 0.15·normalize(loss_inv, 1.0)
                 + 0.15·normalize(loss_val, 2.8), 0, 1)
```

`LOSS_VAL_MAX = 0.5 + (DOMINANCE_CAP − 2)·0.1 = 2.8`. Com a dominância
clampada, `loss_val ≤ 2.8`; no kilombo o mesmo termo chegava a **99.999,8**
porque `dominance = 1e6`. `loss_total ∈ [0,1]`.

### 1.3 Dominância do falso self

Kilombo (`WinnicottHoldingNet`): `alpha = holding`, `beta = 1 − alpha`,
`dominance = beta / (alpha + 1e-6)`.

Rust (`loss::false_self_dominance`): mesma razão, com **clamp explícito**:

```text
raw        = beta / (alpha + 1e-6)         # preservado para auditoria
dominance  = min(raw, DOMINANCE_CAP=25.0)  # publicado
saturated  = raw > 25.0                    # alpha <= 0.04
alpha ∈ [0,1], beta = 1 − alpha            # alpha+beta = 1
```

| alpha | raw | publicado |
|---|---|---|
| 1.00 | 0 | 0 |
| 0.80 | 0.2499997 | 0.2499997 |
| 0.20 | 4.0000 | 4.0000 |
| 0.10 | 9.0000 | 9.0000 |
| 0.04 | 24.0 | 24.0 |
| 0.00 | 1.000.000 | **25.0** (saturado) |

Limiares do kilombo preservados: `> 4.0` ⇒ regime `colapso`;
`> 5.0` ⇒ warning `Severe False Self dominance - True Self encapsulated!`.
`alpha` não finito é tratado como `0`; `alpha` fora de `[0,1]` é clampado
(holding é fração — não existe “holding 55”).

### 1.4 Regime

`estavel` ou `colapso` (sem “estável” com loss no teto). Vira `colapso` se
**qualquer** condição:

1. clivagem Ferenczi (`conectividade média ≤ 1e-5`);
2. tensão somática Groddeck `> 0.8`;
3. `false_self_dominance > 4.0`;
4. `loss_normalized ≥ 0.75` (o critério de loss que o mapa P0 exigia).

Cada causa entra em `warnings` com o valor medido.

### 1.5 Confiança operacional

```text
conf = sigmoid(1.5 − loss_total)     # ∈ (0.62, 0.82) para loss_total ∈ [0,1]
conf *= 0.5 se a dominância saturou
conf *= 0.5 se o regime é colapso
conf  = 0   se loss_total não finito
```

Sempre em `[0,1]`. No kilombo, `confidence` era `1.0` mesmo com
`dominance = 1e6` (só caía para 0.5 acima de 100).

## 2. Persistência (quatro superfícies + metadado do `z_464`)

Cada ciclo grava os mesmos valores em:

1. **`mesh_cycles`** (SQLite WAL), 13 colunas novas com migração idempotente:
   `loss_local`, `loss_max`, `loss_normalized`, `loss_total`, `loss_val`,
   `loss_inv`, `false_self_dominance`, `false_self_alpha`,
   `false_self_beta`, `loss_regime`, `operational_confidence`,
   `loss_components_json`, `loss_warnings_json`.
2. **`service_metrics`** (12 pares chave/valor por ciclo): as mesmas medidas
   + `loss_regime`/`loss_warnings` como `text_value`. Total por ciclo:
   **44 pares** (32 anteriores + 12).
3. **Parquet** — partição `omnimind-mesh-cycle/v3` (54 campos: 41 do v2 +
   13 de loss), `parquet/mesh_cycles/dt=.../run=.../part-<ciclo>.parquet`.
   Partições v1 (40 campos) e v2 (41 campos) continuam legíveis; os campos
   de loss ausentes caem no relatório neutro documentado.
4. **`metrics.json → domain.loss`** — objeto com `value/unit/source` para
   `loss_local`, `loss_max`, `loss_normalized`, `loss_total`, `loss_val`,
   `loss_inv`, `false_self_dominance` (`max`, `raw`, `saturated`),
   `false_self` (alpha/beta), `regime`, `operational_confidence`,
   `components`, `weights`, `warnings` e `constants` (épsilon, cap, piso,
   limiares).
5. **Metadado do artefato `z_464`** — `mesh_z_464.json → loss` (mesmo
   objeto); `--vector-sha` e `--status` devolvem o bloco `loss` do artefato.
   O `sha256` do vetor/payload não muda (o loss é metadado, não entra no
   hash do vetor).

## 3. Invariantes testados

`cargo test -p omnimind-mesh` cobre (além dos 79 testes anteriores):

- `src/loss.rs` (7 unitários):
  - normalização limitada para `0`, `1e-9`, `1.3`, `99.9998`, `1e9`, `-5`,
    `inf`, `NaN`, `loss_max=0/NaN`;
  - independência de escala: `normalize(0.4, 2.0) = normalize(40, 200) =
    normalize(0.004, 0.02) = 0.2`;
  - dominância: `alpha=0 → 25.0` (nunca `1e6`), `alpha=1 → 0`, monótona,
    `alpha+beta=1`, `alpha` fora de `[0,1]` clampado;
  - independência de escala da razão: escalar `(alpha, beta)` por
    `k ∈ {0.5, 2, 10, 1000}` preserva a dominância (≤ 1e-3);
  - regime coerente com cada causa (clivagem, tensão, dominância, loss);
  - relatório sempre em `[0,1]` mesmo com estado extremo
    (`klein_anxiety=1e9`, `groddeck_tension=1e9`, `s_false=-1`);
  - JSON com `constants`, `components`, `weights`, `warnings` e
    `saturated`.
- `tests/loss_contract.rs` (3 integração, serviço real):
  - 3 ciclos: `loss_normalized == normalize_loss(loss_local, loss_max)` na
    linha persistida; `loss_max=1.30`; dominância `≤ 25`; `alpha+beta=1`;
    regime em `{estavel, colapso}`; confiança em `[0,1]`;
  - 12 chaves de loss em `service_metrics` por ciclo;
  - Parquet v3 bit-exato contra o SQLite;
  - `metrics.json → domain.loss` e `mesh_z_464.json → loss` idênticos ao
    último ciclo;
  - `--vector-sha` somente leitura com o bloco `loss`;
  - migração idempotente: banco sem as 13 colunas ganha as colunas e o
    insert volta a funcionar com os defaults do contrato.
- `tests/parquet_roundtrip.rs`: schema v3 (54 campos), v2 (41) e v1 (40)
  legados; round-trip bit-exato dos 13 campos de loss.
- `tests/service_smoke.rs`: `domain.loss` presente, `loss_max=1.30`,
  dominância `< 1000`, `regime ∈ {estavel, colapso}`, 10 componentes/pesos,
  `constants.dominance_cap=25`.

## 4. Evidência real (máquina local, 2026-12-12)

Build release:

```text
cargo build --release -p omnimind-mesh --bin omnimind-mesh-service  → exit 0
cargo test -p omnimind-mesh                                           → 89 testes, 0 falhas
```

(43 unit + 10 algebra + 3 anchor + 3 loss_contract + 5 parquet + 5
persistence + 5 projection + 2 smoke + 1 sigterm + 6 structure + 6 vector =
89; baseline anterior: 79.)

Smoke real `--ticks 3 --interval-ms 50 --state-dir
$OMNIMIND_RUN_ROOT/mesh-loss-agent-o` → exit 0, `status=operational`,
`cycles=3 ok=3 failed=0`, `parquet_ok=true` nos 3 ciclos.

`mesh_cycles` (SQLite):

| ciclo | loss_local | loss_max | loss_norm | loss_total | dominance | regime | conf |
|---|---|---|---|---|---|---|---|
| 1 | 0.361189 | 1.30 | 0.277838 | 0.194486 | 0.118408 | estavel | 0.786761 |
| 2 | 0.431286 | 1.30 | 0.331758 | 0.232231 | 0.118468 | **colapso** | 0.390180 |
| 3 | 0.449593 | 1.30 | 0.345841 | 0.242088 | 0.118729 | estavel | 0.778666 |

O ciclo 2 é o teste de coerência do regime: a telemetria elevou a tensão
somática do Groddeck a `0.910 > 0.8`, o ciclo foi marcado `colapso` e o
warning persistido foi
`regime colapso (ciclo 2): tensão somática Groddeck=0.910`; a confiança caiu
para `0.390` (sigmoid × 0.5). Os ciclos 1 e 3, sem gatilho, ficaram
`estavel` com confiança `0.787/0.779`.

`service_metrics`: 132 linhas = 3 ciclos × 44 pares; as 12 chaves de loss
aparecem 3× cada.

Parquet (`lake_dump` lendo a partição física):

```text
cycle=1 ... loss_local=0.361189 loss_max=1.30 loss_norm=0.277838 loss_total=0.194486 false_self=0.118408 regime=estavel confidence=0.786761
cycle=2 ... loss_local=0.431286 loss_max=1.30 loss_norm=0.331758 loss_total=0.232231 false_self=0.118468 regime=colapso confidence=0.390180
cycle=3 ... loss_local=0.449593 loss_max=1.30 loss_norm=0.345841 loss_total=0.242088 false_self=0.118729 regime=estavel confidence=0.778666
```

`metrics.json` (ciclo 3): `domain.loss.loss_normalized.value =
0.34584070197138267`, `domain.loss.regime.value = "estavel"`,
`domain.loss.constants.dominance_cap = 25.0`,
`domain.parquet.schema_version = "omnimind-mesh-cycle/v3"`,
`domain.parquet.verified_roundtrip = true`.

Artefato `mesh_z_464.json` (ciclo 3): `loss.regime.value = "estavel"`,
`loss.loss_normalized.value = 0.34584070197138267`,
`sha256.vector = 5c254a542f4224a15b8a926f662c5f3526d295e5884f30ec4061e6a11924cf96`,
464 valores, 15 normas de bloco. `--vector-sha` recalculou o SHA e devolveu
`verified=true`, `read_only=true`, `writes=0`, `cap=25.0`. `--status`
devolveu `read_only=true`, `writes=0`, `last_cycle.loss_normalized =
0.34584070197138267`, `last_cycle.loss_regime = "estavel"`.

## 5. O que mudou em relação ao kilombo (e por quê)

| item | kilombo | omnimind-mesh |
|---|---|---|
| `loss_normalized` | `min/max` correto por sub-rede | idêntico, no ciclo inteiro |
| `loss_val` | podia ser `99.999,8` (`dominance=1e6`) | `≤ 2.8`; dominância clampada |
| `false_self_dominance` | `beta/(alpha+1e-6)`, sem teto (`1e6`) | mesma razão, teto `25.0` + `saturated` |
| regime | `estavel` mesmo com loss quebrado | `colapso` se clivagem, tensão, dominância **ou** loss |
| confidence | `1.0` com `dominance=1e6` | penalizada por saturação e colapso |
| persistência | agregados Python | SQLite + Parquet v3 + `metrics.json` + `z_464` |

O crate não porta o treino Torch: porta o **contrato de medição** sobre o
estado que a dinâmica limitada (`StructuredMesh::evolve`) produz. O que era
artefato de divisão por épsilon agora é um número limitado, auditável e
reproduzível a partir da linha persistida.
