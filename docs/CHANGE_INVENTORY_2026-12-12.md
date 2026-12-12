# Inventário de mudanças — 2026-12-12

## Repositórios afetados

| Repo | Branch | HEAD | Estado | Público? |
|---|---|---|---|---|
| omnimind-native | main | d577ee5 | 112 entradas (M/??/D), nada commitado | privado |
| Doxihewu-OmniMind-Kernel | main | 3c8a133 | só untracked `data/`, `reports_runtime/`, `runtime_config/` (daemons da auditoria) | público |
| omni_worker | master | 4882182 | 1 arquivo modificado: `erika_gguf_server.py` (KV type por env) | público |
| omnimind-kilombo | sovereign | ce5c802 | limpo (clone de referência) | privado |
| llama.cpp | master | bbad387 | patch `common/common.cpp` (cb_eval) | terceiro |

## omnimind-native — conteúdo

- 14 serviços: integration-loop, workspace, kernel-core, mesh, ternary,
  septenary, vector, admissibility, shm, affect, bayesian, consciousness, iit,
  shadow (observer).
- Dodecatíade no workspace (12 casas), `mesh.464d` real (z_464), frame
  OMNIHOT1 com 15 módulos.
- P0: machine_id, Qdrant gateado, writers deduplicados, Φ honesto,
  backup/restore dos run DBs + Parquet.
- 21 arquivos de teste novos; suítes: integration-loop 114, workspace 69 +
  shm 15, kernel-core 209, mesh 79, ternary 29, septenary 19, vector 31,
  admissibility 40, shm 15.
- Docs novos: RUNTIME_*, PSYCHOANALYTIC_NETWORK_MAP, PSYCHOANALYTIC_SYSTEM_MAP,
  BACKUP_RUNTIME_DBS, VM_REALITY_QEMU, RUNTIME_DUAL_MODE.
- `requirements.txt`/`requirements-ci.txt` atualizados.

## Proposta de commits (sem push ainda)

1. `feat(runtime): 14 serviços Rust com DB/métricas/Parquet e supervisord`
   — crates, bins, runtime manifest, scripts, docs de runtime.
2. `feat(mesh): z_464 nativo e acoplamento ao SharedWorkspace`
   — omnimind-mesh, workspace mesh ingestion, docs.
3. `fix(p0): machine_id, Qdrant gate, writers, Φ honesto, backup/restore`
   — federation, workspace, backup scripts, docs.
4. `docs: mapas psicanalíticos, VM/QEMU, dual-mode, requirements`
   — docs e requirements.

## Pendências antes de push

- Decidir se o commit 1 inclui todos os 112 arquivos ou se separa por onda.
- Kernel público: remover os diretórios untracked de runtime ou ignorá-los;
  não há mudança de código rastreada.
- omni_worker: o ajuste de KV type é runtime de VM; confirmar se vai no
  público ou fica local.
- `omnimind-native` é privado; push exige confirmação de branch/remote.
- Nada foi commitado/pushado ainda.