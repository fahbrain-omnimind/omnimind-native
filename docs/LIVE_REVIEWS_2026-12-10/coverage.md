# Cobertura — corpus revisado (2026-12-10)

- Corpus total: **8014** arquivos em 5 raízes (`revisao`, `docs/reports`, `docs/reports_runtime`, `docs/relatorios_analises`, `config`).
- Lotes Erika concluídos: **72**; ocorrências de arquivo coberto: **925** (arquivos podem repetir entre lotes).
- Arquivos cobertos por ao menos um lote: **875** (10.9% do corpus).
- Cobertura = leitura por excerto inicial (limite de 1.400 chars por arquivo, salvo configs 700). Não foi leitura integral de todos os arquivos; ver colunas `coverage_status`.

## Cobertura por bucket

| Bucket | Total | Coberto (≥1 lote) | % | Meios |
|---|---:|---:|---:|---|
| revisao_analise | 202 | 96 | 47.5% | 106 |
| revisao_obra | 152 | 113 | 74.3% | 39 |
| revisao_estudo | 363 | 171 | 47.1% | 192 |
| revisao_chunks | 163 | 84 | 51.5% | 79 |
| relatorios | 94 | 74 | 78.7% | 20 |
| reports | 28 | 21 | 75.0% | 7 |
| runtime | 6934 | 246 | 3.5% | 6688 |
| config | 78 | 70 | 89.7% | 8 |
| **total** | **8014** | **875** | **10.9%** | **7139** |

## Cobertura temporal (data no nome; runtime usa timestamp_json)

| Bucket | Com data | Mínimo | Máximo |
|---|---:|---|---|
| revisao_analise | 156 | 2026-09-06 | 2026-12-09 |
| revisao_obra | 6 | 2026-09-09 | 2026-11-16 |
| revisao_estudo | 16 | 2026-10-13 | 2026-11-29 |
| revisao_chunks | 1 | 2026-11-27 | 2026-11-27 |
| relatorios | 22 | 2025-12-09 | 2025-12-11 |
| reports | 6 | 2025-12-09 | 2026-07-16 |
| runtime | 4884 JSON | 2026-02-18 | 2026-12-10 |
| config | 0 | n/d | n/d |

Todos os `mtime` são 2026-12-10 (checkout/extração do live), então não servem como data de conteúdo; a coluna `date_from_name` e o `timestamp_utc` dos JSON de runtime são as referências temporais. Vários nomes de runtime têm datas inválidas (ex.: 1901-47-73) e foram ignoradas.

`index_scored.csv` cruza tipo, tamanho, data, bucket, prioridade heurística (high/medium/low) e status de lote; `reviewed_manifest.csv` lista apenas os arquivos efetivamente lidos por Erika.

## Composição por tipo (corpus completo)

| Ext | Arquivos | Bytes |
|---|---:|---:|
| json | 4970 | 183.7 MB |
| md | 2672 | 33.1 MB |
| txt | 246 | 13.0 MB |
| py | 31 | 0.2 MB |
| service | 18 | 0.0 MB |
| yaml | 15 | 0.1 MB |
| docx | 11 | 5.5 MB |
| log | 8 | 0.1 MB |
| csv | 6 | 0.1 MB |
| png | 6 | 4.8 MB |
| pt | 4 | 3.1 MB |
| (sem ext) | 3 | 0.0 MB |
| gitattributes | 2 | 0.0 MB |
| gitkeep | 2 | 0.0 MB |
| sh | 2 | 0.0 MB |
| ini | 2 | 0.0 MB |
| toml | 2 | 0.0 MB |
| conf | 2 | 0.0 MB |
| sql | 1 | 0.0 MB |
| html | 1 | 0.5 MB |
| sovereign | 1 | 0.0 MB |
| yml | 1 | 0.0 MB |
| properties | 1 | 0.0 MB |
| account_priority | 1 | 0.0 MB |
| code-workspace | 1 | 0.0 MB |
| corrected | 1 | 0.0 MB |
| crontab | 1 | 0.0 MB |
| timer | 1 | 0.0 MB |
| slice | 1 | 0.0 MB |
| yamllint | 1 | 0.0 MB |

## Relatório runtime — JSON estrutural

- `4884` JSON de `docs/reports_runtime` parseados (174.2 MB); 1 erro(s) de parse.
- Faixa de `timestamp_utc`: 2026-02-18T17:00:12.603667+00:00 a 20261210T025350Z.
- 3.234 dos JSON são eventos de caçada autônoma Ogum (`hunt_id`/`trigger_event`/`ogum_state`); os demais têm `status`/`phase`/`summary` e foram agregados por metadata.

## Correções de tipo/formato (índice vs. conteúdo)

- **278 arquivos `.md` são Parquet** (`line_number`/`content`), todos em `docs/`; 31,831 linhas no total. O texto foi extraído para `/tmp/parquet_text/` e lido em lotes `PRQ_*`; o índice estrutural está em `runtime_parquet_index.csv`.
- 8 `.md` binários ou de decodificação não trivial; 15 arquivos zip/docx/xlsx (inclui `.pt`); 6 PNG; 2 textos latin-1. Ver `index_binary_scan.csv`.

## Configurações

- `78` arquivos de `config/` inventariados (203 KB): systemd, YAML/JSON, ini/toml/conf, crontab/timer/slice.

## Arquivos sem lote (índice apenas)

Os demais arquivos estão em `index_corpus.csv` com tipo, tamanho, mtime e data do nome; não foram lidos por Erika por volume (6.934 arquivos de runtime, 246 txt, chunks e demais códigos). Amostras prioritárias dos buckets `runtime`, `txt` e `chunks` estão nos lotes `RUN_*`, `TXT_*` e `CHK_*`.

## Reprodutibilidade

- Modelo: `erika-27b` (Q4_K_M), endpoint `http://127.0.0.1:8098/v1/chat/completions`.
- Ferramentas: `tools/review_api.py`, `tools/run_batches.py`; resultados brutos por lote em `batches.jsonl`.
- Excertos são redigidos antes do envio (chaves/tokens/e-mails/telefones); resumos não reproduzem segredos.
