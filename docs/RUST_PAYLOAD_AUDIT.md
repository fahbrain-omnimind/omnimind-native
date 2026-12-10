# Auditoria de payloads Rust / crates

> STATUS: BASE / RASCUNHO — primeira varredura 2026-12-10. O script é uma
> checagem de sanidade, não uma auditoria de schema/perfil/produção completa.

## Escopo e comando

- Crates: 14 no workspace, incluindo `omnimind-py` (PyO3).
- Testes core: `cargo test --workspace --exclude omnimind-py`
  → **449 passados, 0 falhas**, rc=0.
- Testes PyO3: `cargo test -p omnimind-py` → falha de **link**, não de teste:
  `undefined symbol: PyEval_SaveThread`, `PyUnicode_AsUTF8AndSize`,
  `PyImport_Import`, `Py_InitializeEx`, etc. A build PyO3 precisa do linker/
  libPython adequado (ou `maturin`/feature de extension module); isso é
  pendente de build, não uma prova de falha lógica.
- Marcadores `#[test]` no source: 461; alguns não são coletados/por feature,
  por isso 449 executados no core. `omnimind-py` tem 11 marcadores.

## Varredura de payloads (JSON/CSV)

Comando:

```bash
python3 scripts/audit_rust_payloads.py \
  --paths research_output.json docs/d15_15elements_profiles_2026.json \
          data/consciousness/dodecatiad_live.json \
          data/current_sovereign_state_gemelo.json \
          runtime_config/kernel_basal_pulse_latest.json
```

Resultado da rodada:

- 5 JSON, 0 CSV; 0 strings vazias.
- 10 contêineres vazios:
  - `dodecatiad_live.json`: 2
    (`writers.sovereign_gemelo_54.temporal_internal_scale`,
    `writers.sovereign_gemelo_54.topology`);
  - `current_sovereign_state_gemelo.json`: 8
    (`body_distribution_faces`, `body_distribution_retention_classes`,
    `body_representative_lexemes`, `body_source_agents_top`,
    `dodecatiad...temporal_internal_scale`,
    `dodecatiad...topology`, `interpretive_lexemes`, `upstream_proxy_chain`).
- 30 candidatos a zero: 9 em `d15_15elements_profiles_2026.json`, 20 em
  `current_sovereign_state_gemelo.json`, 1 em `kernel_basal_pulse_latest.json`.
- `research_output.json`: 0 contêineres vazios, 0 zeros, 0 strings vazias.

Esses candidatos **não são automaticamente falhas**. Zeros podem ser métricas
não medidas, swap/temperatura sem dado, valores legítimos de trilha; contêineres
vazios podem ser “não aplicável”. A varredura registra caminho/contagem para
revisão manual, não valor/secreto. Não varredura binária/NPZ nem semântica de
schema.

## Checklist de payload/produção/perfil

Para cada produto de dados, avaliar:

1. **Schema/contrato**: chaves, tipos, unidades, dimensões, versão; ausência
   explícita vs zero; `null`/vazio com significado.
2. **Producer/gate**: quem escreveu, com que permissão/escopo, gate de
   proveniência; não aceitar producer estrangeiro sem marca; evitar
   regeneração/stale sem timestamp/hash.
3. **Produção**: caminho de execução, seed, parâmetros, modelo/versão,
   entradas/saídas, reprodutibilidade, custo/latência.
4. **Perfil**: p50/p95/max, taxa de erro, truncamento, VRAM/RSS, crescimento
   por turno; não confundir mediana com pico.
5. **Zero/vazio**: decidir por campo se zero é válido (não medido) ou falha
   (perda/empty); golden test para contrato; não apagar dado histórico.
6. **Integridade**: hashes/manifesto, retenção, backup, read-only da análise.
7. **Testes**: unit/integration do contrato, golden outputs, regressão,
   concorrência, falha de dependência; `omnimind-py` separado.

## Testes/integração

- `tests/test_audit_rust_payloads.py`: 4 testes (JSON, CSV, CLI fail-on-empty,
  CLI ok) — passam.
- `tests/test_psychodiagnostic_manifest.py`: 4 testes — passam.
- Suíte Python completa a rodar após este lote; `cargo test --workspace
  --exclude omnimind-py` verde 449.
- O script é read-only por padrão; `--json-out` grava relatório privado;
  `--fail-on-empty` só falha em contêiner vazio, não em zero.

## Pendente

- Revisar manualmente os 10 contêineres vazios e 30 zeros; classificar
  válido vs perda; registrar decisão.
- Construir golden/schema por produto crítico; incluir `omnimind-py` com
  build/link correto (maturin/extension module) e 11 testes.
- Auditar binários/NPZ e saídas de ferramentas fora dos JSON/CSV; perfilar
  produção/VRAM/RSS; rodar suíte Python completa e CI.
- Não tratar “zero” como bug automaticamente; a decisão é por campo/contrato.