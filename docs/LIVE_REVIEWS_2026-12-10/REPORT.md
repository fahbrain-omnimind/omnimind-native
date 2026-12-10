# Relatório de revisão — corpus live OmniMind/Kilombo (2026-12-10)

## Veredito curto
Inventário completo de **8.014 arquivos** e revisão por excerto de **875 arquivos únicos (10,9%)** em **72 lotes** Erika, com **0 falhas**. Todos os **187 arquivos de prioridade high** foram cobertos. O corpus tem 278 `.md` que são na verdade Parquet (31.831 linhas), 4.884 JSON de runtime (174,2 MB), 78 configs e forte proliferação de versões do livro-mãe. O live não foi modificado; nada foi commitado/pushado.

## Escopo e método
- Raízes: `revisao/` (880), `docs/reports_runtime/` (6.934), `docs/relatorios_analises/` (94), `docs/reports/` (28), `config/` (78).
- Índice por magic bytes (não só extensão), data/timestamp, tamanho, mtime e título/primeira linha.
- Lotes de 12 arquivos (configs 39), excerto inicial de 1.400 chars (configs 700), redigido antes do envio.
- Erika `erika-27b` (Q4_K_M), endpoint local `http://127.0.0.1:8098/v1/chat/completions`, 4 workers, temperatura 0,2.
- Síntese por bucket com Erika a partir dos resumos dos lotes; citações checadas contra o índice.

## Execução
| Item | Valor |
|---|---:|
| Lotes concluídos | 72 (40 core + 13 obra + 8 RNT + 8 PRQ + 1 HI + 2 pilotos/teste) |
| Falhas | 0 |
| Ocorrências de arquivo | 925 |
| Arquivos únicos | 875 (10,9% de 8.014) |
| Tempo acumulado dos lotes | 9.661 s (~2h41) com 4 workers |
| Mediana/duração máxima por lote | 136,7 s / 202,2 s |
| Tokens totais (input+output) | 585.125 |
| Prioridade high | 187/187 cobertos |

Distribuição por bucket: analises 17 lotes/191 arquivos; estudos 8/96; obras_agentes 14/166 (inclui HI); reports_runtime 24/288 (246 únicos); configs 4/140; txt 3/36; pilotos 2/8.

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
| **total** | **8.014** | **875** | **10,9%** |

Cobertura é por excerto, não leitura integral. 7.139 arquivos ficam só no índice (maioria low priority: telemetria, chunks, txt, códigos).

## Achados que mudam a leitura do corpus
1. **278 `.md` são Parquet** (`line_number`/`content`), todos em `docs/`; 31.831 linhas e 2,58 MB de texto. 96 maiores foram lidos em `PRQ_*`; 182 seguem só indexados.
2. **Runtime é majoritariamente telemetria**: 4.884 JSON (174,2 MB), 3.234 eventos Ogum, 574 com `summary`, 1 erro de parse; faixa 2026-02-18..2026-12-10.
3. **Configs**: 78 arquivos (203 KB), 18 unit systemd (11 `always`, 6 `on-failure`, 1 sem `Restart`); autonomia `FULL` e privileged commands/DLP são os pontos de governança críticos.
4. **Livro-mãe prolifera**: 6 DOCX + múltiplas versões MD/EN/PT; 25 grupos de MD idênticos (50 arquivos) por SHA-1.
5. **Formatos falsos**: 15 zip/docx/xlsx (inclui `.pt`), 8 `.md` binários, 6 PNG, 2 latin-1.

## Bloqueios / limitações
- 7.139 arquivos sem leitura Erika (índice apenas).
- 8 `.md` binários e 1 JSON com erro de parse não foram lidos.
- 10 referências de síntese não existem no índice (9 em obras, 1 em txt); estão marcadas com ⚠️ e não devem ser citadas como evidência.
- Sínteses automáticas podem imprecisar números/fatos; validar nos fontes.
- Não foi executado código nem verificada independentemente a matemática/ciência dos relatórios.
- O live não foi modificado; não houve commit/push.

## Entregas em `/content/omnimind-native/docs/LIVE_REVIEWS_2026-12-10/`
- `index_corpus.csv` (8.014), `index_scored.csv` (prioridade/status), `index_binary_scan.csv` (tipo real).
- `runtime_meta.csv` (4.884 JSON), `runtime_parquet_index.csv` (278 Parquet/31.831 linhas), `config_inventory.csv` (78).
- `batches.jsonl` + `batches_index.csv` (72 lotes), `summaries_by_bucket/`, `synthesis.jsonl` (6 sínteses).
- `coverage.md`, `reviewed_manifest.csv` (875), `findings/00..07`.
- `tools/`: revisão, lotes, síntese, exportação, cobertura, findings e extração Parquet/DOCX.

## Reprodutibilidade
`erika-27b` Q4_K_M, 90k contexto, temperatura 0,2; scripts em `tools/`; intermediários Parquet/DOCX em `/tmp/parquet_text` e `/tmp/docx_text` (regeneráveis por `tools/extract_text.py`). Nenhum segredo/PHI foi escrito no repositório nativo.