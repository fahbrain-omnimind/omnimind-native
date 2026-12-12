# Φ honesto e proveniência de máquina no workspace-service

> Escopo: `crates/omnimind-workspace-core/src/service.rs` e testes do crate.
> Implementação: `docs/RUNTIME_CONTRACT.md` §2 (proibido inventar valor;
> `degraded` com motivo). Auditoria de origem: `analysis_i5/vm_design_audit.md`
> §8.6, §10.3, P0-4, P1-4.
> Data da verificação: 2026-12-12, ~15:20 UTC, nesta VM (L4/Xeon, container).

## 1. Problema corrigido

Antes, o `metrics.json` do workspace publicava:

```json
"phi": {"nats": 14.99999, "normalized": 0.9999995, "status": "measured", "unit": "nats"}
```

…sem `ceiling_hit`, sem `metric_id`, e com o Φ do loop (8.8785 nats) e o do
workspace (14.99999 nats) lado a lado como se fossem a mesma grandeza. O campo
`PhiValue.ceiling_hit` (`types.rs`) era **constante `false`** e o workspace
estava no teto de 15 nats.

Agora todo Φ publicado carrega **identidade, unidade e estado de teto
derivados do valor**, e a precedência entre as fontes é declarada.

## 2. Contrato de Φ

### 2.1 Metric ids (nunca misturar escalas)

| `metric_id` | Fonte | Papel | Unidade / escala |
|---|---|---|---|
| `phi.dodecatiad_federated_nats` | `dodecatiad_live.json → houses.phi_iit_nats` (loop) | **canônico da máquina** (`is_canonical=true`) | nats, teto 15 |
| `phi.workspace_causal_nats` | `workspace.calculate_phi_measurement` (integração causal dos módulos) | medição **local**, `is_canonical=false` | nats, teto 15 |

`host_signal` é telemetria de `/proc` — **não é Φ** e nunca aparece como
`metric_id`.

Cada documento Φ carrega:

```json
{
  "nats": 8.929409106372033,
  "normalized": 0.5952416583120964,
  "unit": "nats",
  "scale": "nats[0,15]",
  "metric_id": "phi.workspace_causal_nats",
  "canonical": "phi.dodecatiad_federated_nats",
  "canonical_metric_id": "phi.dodecatiad_federated_nats",
  "is_canonical": false,
  "ceiling_nats": 15.0,
  "ceiling_hit": false,
  "saturated": false,
  "status": "measured",
  "reason": null,
  "estimator": "workspace.calculate_phi_measurement (causal integration over the module series)"
}
```

Regras:

- `ceiling_hit = nats >= ceiling_nats` — **derivado**, nunca constante.
  Sem valor ⇒ `ceiling_hit: null` (desconhecido ≠ "não saturou").
- `saturated` é sinônimo publicado de `ceiling_hit` (mesmo booleano).
- No Φ federado, o flag do produtor (`phi_iit_nats_capped_saturated`) é
  propagado em `producer_declared_saturated`; se o valor estiver no teto, o
  documento publica `ceiling_hit/saturated = true` mesmo que o produtor diga
  `false`, e registra `ceiling_consistent: false`.
- `producer_source` preserva o rótulo do produtor (`integration_loop_phi_iit`)
  — o workspace não reescreve a proveniência alheia.

### 2.2 Precedência declarada

`domain.phi_precedence` (e cópia em `domain.dodecatiad.phi_precedence`):

```json
{
  "canonical_metric_id": "phi.dodecatiad_federated_nats",
  "canonical_source": "dodecatiad_live.json → houses.phi_iit_nats (omnimind-integration-loop-service)",
  "workspace_metric_id": "phi.workspace_causal_nats",
  "mixing_allowed": false,
  "comparison_rule": "Φ values are comparable only when metric_id, unit and scale coincide; ...",
  "ceiling_rule": "ceiling_hit=true iff nats >= 15 (or the producer's own saturated flag)",
  "saturated": {
    "phi.dodecatiad_federated_nats": true,
    "phi.workspace_causal_nats": false
  }
}
```

Ou seja: a Dodecatíade federada é a fonte canônica; o Φ do workspace é uma
medição local que **não** a substitui e **não** é comparável numericamente a
ela enquanto o `metric_id` diferir. Dois Φ com `metric_id` igual e valores
divergentes > 1 nat são uma inconsistência a ser barrada pelo gate (fora do
escopo deste crate).

## 3. `machine_id` (não é o hostname do container)

Ordem de resolução, registrada em `machine_id_source`:

1. `machine_id` declarado pelo **documento federado** — top-level
   `machine_id`, `machine.machine_id`, `origin.machine_id`, ou
   `writers.<id>.machine_id` → `machine_id_source="federated_document"`.
2. Fallback: identidade **estável de hardware** —
   `sha256("omnimind-machine-v1|" + DMI(sys_vendor, product_name,
   product_version, product_uuid, board_name) + CPU model + nº CPUs + kernel +
   RAM)` → `machine_id="omnimind-machine-v1:<32 hex>"`,
   `machine_id_source="local_stable_dmi"` (regra `local_machine_identity` do
   kilombo, baseada em DMI).
3. Sem nenhum atributo de hardware → `machine_id=null`,
   `machine_id_source="unavailable"` (nada é inventado).

O hostname do container (`/proc/sys/kernel/hostname`, ex. `9f75c1cff230`) é
publicado **apenas** como `container_hostname` (diagnóstico) e nunca como
identidade de máquina. O campo legado `origin.machine` continua sendo o rótulo
declarado pelo documento (ou `null` + `machine_source="absent_in_document"`);
ele não é promovido a `machine_id`.

## 4. Onde os campos aparecem

| Local | Campos |
|---|---|
| `metrics.json` topo | `machine_id`, `machine_id_source`, `container_hostname` |
| `metrics.json.domain.run` | `run_id`, `build`, `started_at`, `machine_id`, `machine_id_source`, `container_hostname` |
| `metrics.json.domain.phi` | bloco Φ honesto (§2.1) + `origin`, `declared_source`, `precedence` |
| `metrics.json.domain.phi_precedence` | precedência declarada (§2.2) |
| `metrics.json.domain.dodecatiad.phi` | Φ federado (§2.1) + `producer_declared_saturated`, `producer_source`, `ceiling_consistent` |
| `metrics.json.domain.dodecatiad.origin` | `machine`, `machine_source`, `machine_id`, `machine_id_source`, `container_hostname` |
| metadata de cada módulo `dodeca.*` (workspace + frame) | `machine_id`, `machine_id_source`, `container_hostname`, `phi.metric_id`, `phi.canonical`, `phi.unit`, `phi.ceiling_nats`, `phi.ceiling_hit`, `phi.saturated` |
| `state.sqlite → workspace_snapshots` | coluna `machine_id` (migração idempotente `ensure_column`), Φ em `phi_nats/phi_normalized/phi_status` |
| `state.sqlite → service_metrics.text_value` | `phi_metric_id`, `phi_ceiling_hit`, `machine_id`, `machine_id_source` |
| `service.json` | `machine_id`, `machine_id_source`, `machine_id_basis`, `container_hostname` |
| `--status` (read-only) | `machine_id`, `machine_id_source`, `container_hostname`, `last_snapshot.machine_id`, `dodecatiad.machine_id` |

## 5. Evidência de execução (3 ciclos, build release)

```bash
CARGO_TARGET_DIR=/tmp/omnimind/target-agent-i \
  cargo build --release -p omnimind-workspace-core --bin omnimind-workspace-service

# A) federação real do loop (sem machine_id declarado)
OMNI_DODECATIAD_LIVE=/tmp/omnimind/run/integration-loop/federation/dodecatiad_live.json \
  target-agent-i/release/omnimind-workspace-service --ticks 3 --interval-ms 50 \
  --state-dir /tmp/omnimind/agent-i/smoke-real --shm-path /tmp/omnimind/agent-i/shm-real.bin

# B) fixture = cópia do documento real com machine_id declarado e Φ=15.0/saturado
OMNI_DODECATIAD_LIVE=/tmp/omnimind/agent-i/fed-fixture/dodecatiad_live.json \
  ... --state-dir /tmp/omnimind/agent-i/smoke-fed --shm-path /tmp/omnimind/agent-i/shm-fed.bin
```

Observado (A, federação real):

> O Φ do workspace varia alguns milésimos de nat entre execuções (perturbação
> Langevin do backend); os números abaixo são de uma execução concreta. O que
> é invariante é a identidade/unidade e a regra de saturação.

- `cycles_total=3`, `cycles_ok=3`, `status=operational`, `modules=14`,
  frame `verified=true` (cycle 3, 14 módulos, SHA-256).
- `domain.phi`: `nats=8.929409106372033`, `metric_id=phi.workspace_causal_nats`,
  `canonical=phi.dodecatiad_federated_nats`, `unit=nats`,
  `ceiling_nats=15.0`, `ceiling_hit=false`, `saturated=false`.
- `domain.dodecatiad.phi`: `nats=8.878521735832345` (Φ do loop),
  `metric_id=phi.dodecatiad_federated_nats`, `is_canonical=true`,
  `producer_declared_saturated=false`, `producer_source=integration_loop_phi_iit`.
- `machine_id=omnimind-machine-v1:2a07fc857d19df8277d98f9c24067ae2`
  (`local_stable_dmi`); `container_hostname=9f75c1cff230` (≠ machine_id).
- DB: 3 linhas em `service_metrics`, 3 em `workspace_snapshots`,
  `COUNT(DISTINCT machine_id)=1`.

Observado (B, valor no teto + `machine_id` no documento):

- `domain.dodecatiad.phi`: `nats=15.0`, `normalized=1.0`,
  `ceiling_hit=true`, `saturated=true`, `producer_declared_saturated=true`,
  `ceiling_consistent=true`.
- `domain.phi_precedence.saturated = {federated: true, workspace: false}`
  (o Φ do workspace medido no mesmo ciclo foi 8.9305, `ceiling_hit=false`) —
  os dois Φ **não** foram fundidos.
- `machine_id=omnimind-machine-v1:fed-doc-fixture-0001`,
  `machine_id_source=federated_document`; `container_hostname` separado.
- `--status`: exit 0, `read_only=true`, diretório de estado inalterado
  (hash de `find -printf` antes/depois), `last_snapshot.machine_id` e
  `dodecatiad.machine_id` iguais ao documento.

Testes: `cargo test -p omnimind-workspace-core` → 60 testes verdes (11 novos em
`tests/phi_honesty_and_machine.rs`); `cargo test -p omnimind-shm` → 15 verdes.

## 6. Limites declarados

- **`types.rs` não é deste dono.** `PhiValue::from_nats`/`from_normalized`
  ainda gravam `ceiling_hit:false`. O `service.rs` não confia nesse campo:
  deriva `ceiling_hit`/`saturated` do valor no momento de publicar. Quem ler
  `PhiMeasurement` diretamente (fora do `metrics.json`) ainda vê o flag antigo
  — a correção do construtor cabe ao dono de `types.rs`.
- **O loop ainda não publica `machine_id`.** Enquanto não publicar, o
  workspace usa `local_stable_dmi` e rotula isso. Quando o documento passar a
  trazer `machine_id`, ele vence automaticamente
  (`machine_id_source="federated_document"`), sem mudança de código.
- **Parquet** não tem coluna de saturação nem de `machine_id`; a leitura
  Parquet deriva o teto do valor e aceita `phi_iit_nats_ceiling`/
  `phi_iit_nats_capped_saturated`/`machine_id` do payload quando existirem.
- **Precedência Parquet × JSON** permanece JSON-first com fallback Parquet
  (não alterada aqui; ver `docs/RUNTIME_DODECATIAD_WORKSPACE.md`).
- Os testes `three_ticks_persist_rows_metrics_and_readable_frame` e
  `fixture_12_houses_become_modules_db_rows_and_metrics` afirmavam
  `status=degraded` mesmo com todas as fontes presentes (estado anterior à
  mudança de 15:03 do serviço). Foram corrigidos para a regra honesta:
  `operational` ⇔ `degraded_reasons` vazio.