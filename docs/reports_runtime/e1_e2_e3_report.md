# Experimento Cruzado E1 + E2 + E3 (Series Vivas & QBF Cache)

## E1 — Integridade de `dodecatiad_live.sqlite`
- Total de linhas: `51338` | Chaves unicas `(cycle, writer_id, machine_id, run_id)`: `47848` | Duplicatas: `3490`
- `payload_json` unicos nos ultimos 500 snapshots: `500/500`
- Pares com `phi` identico entre `mid_1k` e `recent_1k`: `178/1000`
- `mid_1k` cycles `15373..16372` vs `recent_1k` cycles `45714..46713`

## E2 — Malha 464D: Transicao e Fluxo 3 (`mesh/state.sqlite`)
- Por `anchor_source`: `[('local_anchor_db:nodes+edges', 32535, 16214, 48748, 0.1941174683767434, 0.09296426518904104), ('none', 16213, 1, 16213, 0.06198732699672294, 0.01819767861041912)]`
- Por `operator` (com `local_anchor_db`): `[('C', 8135, 0.17718668250704112, 0.09297094647004608), ('I', 8132, 0.20257116367686587, 0.09297017774779973), ('N', 8137, 0.213935141583308, 0.09296882244487707), ('R', 8139, 0.18277424994556551, 0.09296565525220449)]`
- Por `loss_regime` (com `local_anchor_db`): `[('colapso', 70, 0.19056414406399158), ('estavel', 32473, 0.1941235100699322)]`

## E3 — Auditoria `qbf_live_cache` na VM
- Arquivos/tabelas `*qbf*` encontrados em `run_root` ou `omnimind-native`: `0` (21 falsos positivos de substring em `$OMNIMIND_REPO_ROOT/target/debug/incremental/*.o` omitidos)
- Conclusao E3: `qbf_live_cache` ainda nao existe em `omnimind-native`; port como crate `omnimind-qbf-live` e P0 para reconstrucao local.
