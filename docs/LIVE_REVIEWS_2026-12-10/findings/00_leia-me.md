# Leia-me — revisão do corpus live (2026-12-10)

## O que foi feito
- Inventário completo de **8.014 arquivos** em 5 raízes (`revisao`, `docs/reports`, `docs/reports_runtime`, `docs/relatorios_analises`, `config`), com tipo, tamanho, mtime, data do nome e primeira linha/título.
- Correção de tipo por magic bytes: 278 `.md` são Parquet (`line_number/content`), 15 zip/docx/xlsx, 8 binários, 6 PNG e 2 latin-1.
- **72 lotes** Erika (`erika-27b`, Q4_K_M, endpoint local), 4 workers, com excertos redigidos antes do envio; 925 ocorrências / **875 arquivos únicos** (10,9% do corpus).
- Todos os **187 arquivos de prioridade high** foram cobertos; 4.884 JSON de runtime foram parseados estruturalmente (174,2 MB; 1 erro de parse); 278 Parquet têm 31.831 linhas indexadas.

## Cobertura por bucket

| Bucket | Total | Cobreto | % |
|---|---:|---:|---:|
| revisao_analise | 202 | 96 | 47,5% |
| revisao_obra | 152 | 113 | 74,3% |
| revisao_estudo | 363 | 171 | 47,1% |
| revisao_chunks | 163 | 84 | 51,5% |
| relatorios | 94 | 74 | 78,7% |
| reports | 28 | 21 | 75,0% |
| runtime | 6.934 | 246 | 3,5% |
| config | 78 | 70 | 89,7% |
| **total** | **8014** | **875** | **10.9%** |

## Como usar
- `index_corpus.csv` / `index_scored.csv`: inventário e prioridade.
- `reviewed_manifest.csv`: arquivos efetivamente lidos e lote.
- `batches.jsonl`: resumo bruto de cada lote (modelo, tempo, tokens, arquivos).
- `summaries_by_bucket/`: resumos agrupados.
- `findings/`: síntese por bucket com citações verificadas/flagadas; `07_crosscutting.md` traz qualidade de dados e lacunas.
- `runtime_meta.csv`, `runtime_parquet_index.csv`, `config_inventory.csv`: índices estruturais.

## Privacidade e integridade
- Excertos são redigidos (chaves, tokens, JWTs, e-mails, telefones) antes do envio à Erika local.
- Não foram escritos segredos nem PHI no repositório nativo; textos de Parquet/DOCX ficaram em `/tmp` (intermediários, regeneráveis por `tools/extract_text.py`).
- O live não foi modificado (git status limpo antes e depois da tarefa).

## Reprodutibilidade
- `tools/review_api.py`, `tools/run_batches.py`, `tools/synthesize.py`, `tools/export_summaries.py`, `tools/make_coverage.py`, `tools/make_findings.py`, `tools/extract_text.py`.
- Modelo: `erika-27b` (Q4_K_M), `http://127.0.0.1:8098/v1/chat/completions`; contexto 90k; temperatura 0,2; saída máx. 1.100–1.400 tokens por lote.
- Nenhum commit/push foi feito.

## Limitações
- Cobertura por excerto, não leitura integral; 7.139 arquivos seguem só no índice.
- Sínteses automáticas podem conter referências hallucinadas (10 marcadas); validar antes de citar.
- Runtime JSON é majoritariamente telemetria Ogum (3.234 eventos), não narrativa.
