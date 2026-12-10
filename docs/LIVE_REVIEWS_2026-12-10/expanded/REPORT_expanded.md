# Revisão ampliada — relatório executivo (2026-12-10)

## Veredito curto

Ampliação da revisão Erika sobre o corpus live de 8014 arquivos: **1107** arquivos cobertos por ao menos um excerto (13.8%), de 875 na base (10.9%). **+232** arquivos em 20 lotes EXP autoritativos (6 re-executados com saída maior, suffix R), sem falhas. O live não foi modificado; nada foi commitado/pushado.

## Lacunas fechadas

- **128 Parquet `.md` não lidos** (10.132 linhas no total; 2 stores com conteúdo binário).
- **6 `.md` falsos positivos de binário** (UTF-8 válido, 0 controles) + 2 já lidos em lotes base.
- **1 JSON truncado** (`v43_papers_implementation_vector_status_latest.json`, 3.542 B) reparado com `}` e lido.
- **5 DOCX** `Computacao_Psicanalitica` v3.0–v3.2 (EN/BR) extraídos e lidos.
- **32 arquivos high/medium de texto** não lidos (9 tratados Yochanan, 9 análises raiz, 5 relatórios, 3 reports, 5 configs e 1 JSON pequeno).
- **60 low-priority** (30 análise + 30 estudo) por tamanho, para validar a cauda.
- **9 JSON grandes** (phi_500_cycles) e **6 PNG** validados estruturalmente (esquema/contagens/dimensões), sem pretensão de leitura textual.
- **Validação de referências**: 1.283 referências citadas em síntese/resumos/findings; 1.094 no índice, 152 com caminho diferente (existem), 15 fora das 5 raízes, 7 ferramentas, 15 genuinamente ausentes.

## Achados que mudam a leitura

1. **Parquet**: os 128 stores não lidos são sobretudo snapshots de runtime/digests; 2 contêm bytes brutos PAR1 em vez de texto (corrupção/placeholder).
2. **Falsos positivos de binário**: os 8 `.md` marcados como binários são UTF-8 limpo; 2 já estavam cobertos em EST_01/REL_04, restando 6.
3. **DOCX Computacao_Psicanalitica**: 5 versões (v3.0–v3.2, EN/BR) eram o maior bloco ainda sem leitura; agora lidas por excerto.
4. **High/medium**: as análises Yochanan `expanded/*.txt` (30–84 KB) e as 9 análises raiz (14–17 KB) fecham a principal lacuna de texto; os configs medium são pequenos e operacionais.
5. **JSON grandes**: 8 rodadas de validação phi (200–800 ciclos) com phi_final 0.657–1.0; duas cópias idênticas (SHA-256 igual) de `..._122750.json`; `codebase_analysis` tem 784 issues (3 CRITICAL DELETE_COLLECTION, 655 HIGH, 126 MEDIUM) em 427 arquivos.
6. **Referências**: 3 referências de síntese ausentes de fato (`ESTRATEGIA_FEDERACAO_GITHUB_20251222.md`, `open_execution_mesh_latest.json`, `omnimind-autonomous-loop.service` — esta última descrita como quebrada na própria síntese) e 1 com caminho diferente (`agentes_recuperados/test_agent_protocol.py` existe em `tests/`). O relatório base informava 10; a checagem agora dá 3 ausentes + 1 caminho diferente.

## Bloqueios / limitações

- Cobertura por excerto, não integral; 2 Parquet com conteúdo binário não são legíveis como texto.
- 6 lotes EXP foram re-executados com suffix R (saída 3.000/2.200 tokens) para cobrir 100% dos arquivos; há 1 registro de timeout da passada R abandondada (EXP_PRQ03R com 3.000 tokens), sem efeito na contagem autoritativa.
- Os artefatos base (`coverage.md`, `reviewed_manifest.csv`, `index_scored.csv`) seguem em 875/72; este relatório traz o delta. Regenere com `tools/make_coverage.py` se quiser mesclar.
- PNG/JSON grandes: validação estrutural, não interpretação visual/semântica completa.
- Sínteses automáticas podem imprecisar números; validar nos fontes.
- Nada foi escrito no live; sem commit/push.

## Entregas em `expanded/`

- `gap_inventory.csv` (232 arquivos selecionados), `coverage_expanded.md` (delta por bucket/prioridade), `REPORT_expanded.md` (este), `validacao_referencias.csv` (1.283 referências), `validacao_json_grande.csv` (9 JSON estrutural), `synthesis_expanded.jsonl` (síntese Erika), `falhas_pass_R_timeout.jsonl` (auditoria). Ferramentas em `tools/`: `plan_expanded.py`, `run_expanded.py`, `synthesize_expanded.py`, `validate_refs.py`, `make_expanded.py`.

## Reprodutibilidade

- Erika `erika-27b` Q4_K_M, endpoint `http://127.0.0.1:8098/v1/chat/completions`, temp 0,2, 4 workers. Lotes EXP_* em `batches.jsonl`; texto intermediário em `/tmp/parquet_text`, `/tmp/docx_text`, `/tmp/json_fixed`.