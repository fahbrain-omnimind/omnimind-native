# Knowledge search/cross para Erika (read-only)

Data: 2026-12-10. Escopo: buscar e cruzar, para o control plane/Erika, datasets
públicos HuggingFace em Parquet, textos/logs locais, arquivos `tar`/`zip`/`gz`,
SQLite e Parquet local. A implementação é lexical (`ILIKE`/`LIKE`), com citações
(caminho/linha/row ou URL). Não é vector DB, não faz rerank semântico e não
escreve nas fontes. O notebook Kaggle foi usado só como referência de
requisitos (zero-download Parquet, lanes, task bus, RAG); este código não copia
o notebook.

## Composição

- `knowledge/parquet.py`: busca Parquet local/HTTPS com DuckDB. Usa
  `httpfs` + URLs `https://huggingface.co/datasets/.../resolve/...` (range
  requests, sem download do dataset). Valida só `SELECT/WITH/DESCRIBE/SHOW/
  SUMMARIZE`, bloqueia escrita/controle, exige a URL do repo alvo e rejeita
  outras URLs de datasets HF. Escapa `%`, `_` e `\` no `LIKE` (para `_` ser
  literal). Retorna `filename`/`file_row_number` quando o build do DuckDB
  suporta; senão, fallback sem localização com nota.
- `knowledge/hf.py`: catálogo (`HfApi.list_datasets`), listagem de Parquet
  (`list_repo_files`), `schema`, `search_dataset` e `query_dataset`.
  `HF_TOKEN` é opcional; sem token, públicos funcionam. Privados exigem token
  e `include_private=true`. `knowledge/hf_auth.py` também aceita um token de cache `~/.cache/huggingface/token` / `~/.huggingface/token` somente se for arquivo regular, owned pelo usuário, não symlink e 0600; `scripts/hf_auth.py` mostra a origem e valida sem imprimir o token. O MCP público do hipergrafo continua sem token (dados públicos).
- `knowledge/local.py`: buscas read-only em textos (com caps por arquivo/
  quantidade, exclusão de `target`, `build`, `node_modules`, etc., ordenação
  por prioridade/tamanho), arquivos (streaming em memória, sem extrair),
  SQLite (`mode=ro` + `PRAGMA query_only=ON`) e Parquet local. Lanes:
  `local_text`, `local_archive`, `local_sqlite`, `local_parquet`.
- `knowledge/cross.py`: descobre até 3 repos públicos por padrão (env
  `OMNI_KNOWLEDGE_HF_REPOS` sobrescreve), busca HF e local, funde/dedup por
  `(source, location)` e devolve `sources`/`lanes`/hits ordenados por score.
- `scripts/erika_knowledge_search.py`: CLI read-only (JSON por padrão ao
  redirigir; text quando TTY). `--catalog`, `--schema`, `--mode hf|local|cross`.
- `server/erika_server.py`: control plane `:8081` com
  `/knowledge/catalog`, `/knowledge/schema`, `/knowledge/search` e
  `/knowledge/cross`. A resposta sempre traz `read_only: true` no endpoint.

## Endpoints (control plane)

`POST /knowledge/search` e `POST /knowledge/cross` aceitam:

```json
{
  "query": "retired psi",
  "mode": "cross",
  "repo": "fabricioslv/omnimind-dodecatiad-v3-evidence",
  "roots": ["/content/omnimind-native/docs"],
  "archives": ["/tmp/omnimind/knowledge.zip"],
  "dbs": ["/content/omnimind-native/data/monitor/machine_ternary.sqlite"],
  "k": 3,
  "include_private": false,
  "max_files": 20000,
  "max_bytes": 2000000,
  "max_members": 2000,
  "max_parquet_files": 20
}
```

- `mode=hf`: um repo (`repo` ou `repos[0]`); `repos` com >1 exige `repo`.
- `mode=local`: só lanes locais (texto/arquivo/SQLite/Parquet).
- `mode=cross`: HF + local; `repos` sobrescreve a descoberta padrão.
- `k` é por lane/source e é limitado a 1–50 no servidor (o CLI aceita mais).
- Caminhos inexistentes retornam 400; erro de HF sem hits retorna 502; erros
  parciais de cross/local ficam em `errors` com 200.

`GET /knowledge/catalog?author=fabricioslv&search=&include_private=false&limit=100`
e `GET /knowledge/schema?repo=...&file=&revision=main` são read-only.

Exemplo validado em :8081:

- catalog: 62 públicos de `fabricioslv` (naquele dia).
- schema do evidence dataset: 50 colunas.
- `search` local sobre fixtures: 8 hits em 4 lanes.
- `hf` search `retired_20261114`: 1 hit (row 0).
- `cross` `retired psi` com 1 repo + fixtures: 5 hits (`hf=1`, cada lane
  local=1), ~2,8 s.

## CLI

```bash
# catálogo público (62 no dia da validação)
python3 scripts/erika_knowledge_search.py --catalog

# schema de um dataset
python3 scripts/erika_knowledge_search.py \
  --schema --repo fabricioslv/omnimind-dodecatiad-v3-evidence

# local só (textos, arquivos, SQLite, Parquet sob as roots)
python3 scripts/erika_knowledge_search.py -q "psi sigma" --mode local \
  --roots /content/omnimind-native/docs --k 5

# HF só
python3 scripts/erika_knowledge_search.py -q "retired_20261114" --mode hf \
  --repo fabricioslv/omnimind-dodecatiad-v3-evidence --k 3

# cross HF + local (descoberta padrão de repos se não passar --repo)
python3 scripts/erika_knowledge_search.py -q "retired psi" --mode cross \
  --repo fabricioslv/omnimind-dodecatiad-v3-evidence \
  --roots /content/omnimind-native/docs --k 2 --format text
```

Variáveis: `OMNI_KNOWLEDGE_AUTHOR` (default `fabricioslv`),
`OMNI_KNOWLEDGE_ROOTS` (separado por `:` no Linux),
`OMNI_KNOWLEDGE_ARCHIVES`, `OMNI_KNOWLEDGE_DBS`,
`OMNI_KNOWLEDGE_HF_REPOS` (CSV para a descoberta de cross). `HF_TOKEN` é
opcional; use apenas se for necessário acessar privados. A fallback de cache é a do `knowledge/hf_auth.py` (0600, não symlink); `python3 scripts/hf_auth.py --check` valida sem vazar o token.

Roots padrão: `/content/omnimind-kilombo-sovereign`,
`/content/OMNIMIND-KILOMBO-LIVE`, `/content/omnimind-native`,
`/tmp/omnimind/erika_review`. DBS padrão: as bases de runtime do repo e
`/tmp/omnimind/erika_live`. Arquivos padrão: globs em `/content` e
`/tmp/omnimind` (`.tar.gz`, `.tgz`, `.tar`, `.zip`, mais o snapshot
Doxihewu). Para buscar algo específico, passe `--roots/--archives/--dbs` ou
as variáveis acima; isso evita varrer diretórios grandes.

## Política read-only/segurança

- HF: somente SELECT/WITH/DESCRIBE/SHOW/SUMMARIZE; bloqueia `INSERT/UPDATE/
  DELETE/DROP/ALTER/CREATE/TRUNCATE/ATTACH/INSTALL/LOAD/COPY/SET/PRAGMA`;
  a SQL precisa conter a URL de resolve do repo alvo e não pode apontar para
  outro dataset HF. `query_dataset` existe na biblioteca com essa política,
  mas não é exposto como endpoint bruto (a superfície HTTP é catalog/search/
  schema, mais estreita).
- Local: textos são lidos e descartados; arquivos são lidos em memória com
  caps (`max_files`, `max_bytes`, `max_members`, `max_member_bytes`) e nunca
  extraídos para disco; SQLite abre com `file:...?mode=ro` +
  `PRAGMA query_only=ON`; Parquet local é read-only. Não há escrita, execução
  de conteúdo ou path extraction.
- Respostas não imprimem tokens; `HF_TOKEN` fica só no ambiente; a fallback de cache exige 0600/arquivo regular/não symlink. O control
  plane atual foi iniciado em `127.0.0.1:8081` (sem exposição externa). O MCP público do hipergrafo não usa HF token; a fase privada exige pipeline separado.
- Control plane: bind padrão `127.0.0.1` e auth fail-closed (token quando
  habilitado; loopback auto-auth; non-loopback sem token recusa 503) já
  implementados. Pendente: rate limit/semaphore, limites por tenant/IP e
  política de exposição de datasets privados. A implementação é read-only, mas
  não deve ser exposta sem essa camada.

## Limites/performance

- Busca lexical, não semântica; sem embeddings/rerank (o notebook tinha
  `semantic_rerank`, aqui não implementado). A coluna de texto escolhida é
  até 4 colunas VARCHAR/STRING/TEXT; a biblioteca aceita `text_cols` explícito.
- `cross` descobre repos pelo catálogo (prefira `dodecatiad`, `evidence`,
  `engines-port`, `public-base`, `neuro-bio`) e usa no máximo 3; primeiro
  acesso pode puxar schema/metadados. Datasets grandes/muitos arquivos podem
  ser lentos; use `--repo`/`OMNI_KNOWLEDGE_HF_REPOS` e `k` modestos.
- Local: caps e ordenação por prioridade evitam varredura total de
  `target/`/build; diretórios grandes ainda podem levar segundos. Arquivos
  binários/membros não-textual são ignorados; `.gz` simples é tratado como
  um membro; `tar`/`zip` são streamados.
- SQLite varre colunas textuais e limita linhas por tabela (`max_rows*20`
  internamente) antes de pontuar; bancos muito grandes podem ser mais lentos.
- `hf://` com a extensão `hf` do DuckDB deu 404 neste ambiente (1.3.2);
  por isso usa-se `httpfs` + HTTPS resolve. Não há download completo do
  dataset, mas cada arquivo lido é buscado por HTTP.

## Validação (2026-12-10)

- `tests/test_knowledge.py`: 9 testes (texto, tar/zip/gzip, SQLite + escape de
  `_`, Parquet local + escape, lanes, política read-only, cross/dedup, CLI
  JSON/validação) — passando.
- `tests/test_erika_server.py`: 3 testes de endpoints (local real, catalog/
  schema/cross com mocks, HF mock + 502) — passando.
- Suite Python completa: 68 passed (incluindo os novos).
- Live em `:8081` após rebuild: catalog 200/62, schema 200/50 colunas, local
  200/8 hits, hf 200/1 hit, cross 200/5 hits, validações 400. O control
  plane foi reiniciado com `ERIKA_CTX_SIZE=65536` e caminhos simulados
  `/tmp/omnimind/omnimind/ternary*`; `/v1/models` agora reporta 65536.
- `scripts/audit_erika_runtime.sh`: checagens de catalog e local search
  read-only; 1 WARN esperado de ALSA headless, sem FAIL.
- Smoke HF opcional: `scripts/smoke_knowledge_hf.sh` (rede/token se precisar
  de privado; não roda no CI).

Não é benchmark/QA nem substitui calibração; é busca/cruzamento read-only
para Erika e para revisões. Hardening e integração profunda no loop de
inferência continuam pendentes.