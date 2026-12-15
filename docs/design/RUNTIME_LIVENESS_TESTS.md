# Testes de runtime: liveness, DB viva e malha viva

Os testes unitários (`cargo test`) provam funções; **não provam** que o
runtime está operando. Um sistema pode ter 100% dos unit tests verdes e estar
metade ausente, com DB congelado, métricas velhas ou malha parada. Este
documento define a camada que responde “está operando de fato?”.

## 1. Por que repensar

O diagnóstico anterior mostrou: testes passando e, ao mesmo tempo,
`/proc/omnimind` ausente, DBs do plano vivo inexistentes, frame/malha parados
e 10 crates sem serviço. Unit test não detecta isso porque testa a função
isolada, não o processo vivo, o banco crescendo ou a fonte real.

## 2. Camadas de teste

1. **Unitário/contrato** (`cargo test`): funções, schemas, CLI, status
   read-only, SIGTERM. Continua necessário, mas é o nível mais baixo.
2. **Liveness** (`scripts/omnimind_runtime_doctor.py`): PID vivo, métricas
   frescas, `cycles_total` avançando, DB crescendo por ciclo, integridade/WAL.
3. **Consistência cruzada**: `metrics.json` ↔ SQLite ↔ frame OMNIHOT1
   (cycle, módulos, `frame_verified`, sha256).
4. **Honestidade/falso verde**: `status=operational` com fonte ausente ou
   `degraded_reasons` preenchido é **falha**; `degraded` com motivo é aceito,
   mas o veredito global não é verde.
5. **Malha viva**: frame OMNIHOT1 com módulos > 0, cycle avançando, histórico
   no DB; `mesh_464d`/`state_104d`/`dodecatiad_live` aparecem como
   `not_exposed`/`not_localized` enquanto não houver serviço real.
6. **Falha injetada**: matar/SIGSTOP, métricas velhas, DB travado/corrompido,
   fonte removida; o doctor deve acusar, não passar.
7. **Continuidade**: stop/start, linhas append (sem reset), WAL checkpoint,
   `run_id` novo e histórico preservado.

## 3. Doctor

```bash
scripts/omnimind_runtime_doctor.py --interval 3
scripts/omnimind_runtime_doctor.py --json
scripts/omnimind_runtime_doctor.py --require-operational   # CI: degraded = fail
```

Exit codes:

- `0` — todos os serviços presentes estão operational, vivos, frescos, com DB
  crescendo e frame/malha avançando.
- `2` — há `degraded`/`absent` honesto (ex.: `/proc/omnimind` ausente).
- `1` — falso verde/inconsistência: processo morto, métrica velha, ciclo
  parado, DB não cresce, frame inválido, operational sem fonte.

O doctor (`scripts/omnimind_runtime_doctor.py`) cobre hoje todos os **14**
serviços presentes em `runtime/manifest.yaml` (`integration-loop`, `workspace`,
`kernel-core`, `mesh`, `admissibility`, `affect`, `bayesian`, `consciousness`,
`iit`, `septenary`, `shadow`, `ternary`, `vector`, `shm`). O relatório inclui
um bloco `system` com `/proc/omnimind`, módulo carregado, frame OMNIHOT1 e o
status explícito de `mesh_464d`, `state_104d` e `dodecatiad_live`.

## 4. O que conta como “operando”

- processo existe e PID confere;
- `updated_at` recente (≤ 15 s; ajustar por intervalo);
- `cycles_total` aumenta em ≥1 durante o probe;
- pelo menos uma tabela de domínio cresce (`loop_cycles`,
  `workspace_snapshots`, `engine_metrics`);
- `PRAGMA integrity_check=ok` e `journal_mode=wal`;
- frame OMNIHOT1: magic, cycle avançando, módulos > 0, `frame_verified=1`;
- `metrics.json` e DB contam a mesma história (cycle/rows).

## 5. O que ainda falta (próximas camadas)

- injeção de falha automatizada (kill/SIGSTOP, DB lock, corrupção, fonte
  removida) com asserts de exit code;
- doctor por serviço no `cargo test`? Não: liveness é teste de processo, roda
  em CI com a stack de pé;
- teste de continuidade com restart e verificação de histórico;
- quando `mesh_464d`, `104D` e Dodecatíade virarem serviços, trocar
  `not_exposed` por checks reais (módulos, histórico, phi/Σ, endpoints);
- gate de CI: `cargo test` + `doctor --require-operational` para release;
  `doctor` sem `--require-operational` para ambientes degradados conhecidos.

## 6. Nota sobre evidência histórica (2026-12-12) vs. estado atual (2026-12-15)

No snapshot inicial de 2026-12-12 havia apenas 3 serviços ativos (`workspace` em
`degraded` e `mesh_464d=not_exposed`). No estado atual da VM (2026-12-15), todos
os 14 serviços do runtime operam com `status=operational`, com `mesh_464d` e
`dodecatiad_live` ativos e alimentando o `workspace`.

*(Evidência histórica original de 2026-12-12 preservada abaixo para referência
de diagnóstico de degradação):*

```
SYSTEM proc_omnimind=False kernel_module=False omnihot1=... mesh_464d=not_exposed state_104d=not_localized
integration-loop   operational  alive=True cycles=255->258 db={'loop_cycles': 3, 'service_metrics': 3}
workspace          degraded     alive=True cycles=241->243 db={'workspace_snapshots': 2, 'service_metrics': 2}
kernel-core        operational  alive=True cycles=257->260 db={'engine_metrics': 261, 'service_metrics': 15}
OVERALL degraded (exit 2)
```

Isso é o comportamento correto: verde só quando processos, DBs e malha
estiverem realmente vivos; `degraded` explícito não é falha silenciosa.