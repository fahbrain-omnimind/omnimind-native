# MCP/CLI somente leitura do hipergrafo público AVMM

Este documento descreve `mcp/omnimind_hypergraph_mcp.py`, um servidor MCP/CLI
**read-only** para o hipergrafo público `avmm-hypergraph-v1` em
`/tmp/data/avmm/hg-public/hypergraph-public.json` (90 repos, 89 IDs únicos,
47.578 nós, 47.489 arestas, 47.488 arquivos, 1 duplicado ligado por
`same_repo_id`).

Objetivo: deixar o hipergrafo disponível para Hermes/Cline/operadores e para
os agentes, sem escrever dados, sem executar SQL arbitrário e sem vazar dados
privados/local. A fase privada continua separada e exige token/approval/
sanitização; este MCP não a cobre.

## Dados e segurança

- Fonte pública verificada: `hypergraph-public.json` + `manifest.sha256` no
  mesmo diretório. O MCP verifica o SHA-256 de **todos** os arquivos listados
  no manifesto (JSON, Parquet, edges e docs) e recusa se um arquivo listado
  faltar ou algum hash divergir (fail-closed). Sem manifesto, carrega com
  `manifest_verified=false` e aviso; manifesto sem o JSON ou com hash é erro.
- Só leitura: nenhuma escrita, nenhum `sqlite3`/`duckdb` com escrita, nenhum
  caminho arbitrário fornecido por tool. As tools aceitam IDs/repo IDs/queries,
  não caminhos de arquivo.
- `public_hf_only=true`, `local_included=false` e
  `requires_private_review=false` são obrigatórios. Grafos com nós privados,
  dados locais, revisão privada pendente, schema desconhecido, arestas
  inválidas, estatísticas inconsistentes ou caminhos internos (`/home`,
  `/tmp`, `/content`) são recusados (fail-closed).
- Raízes permitidas por padrão:
  `/tmp/data/avmm/hg-public` e `/tmp/data/avmm/hg-public-redacted`.
  Operadores que publiquem o grafo em outro lugar podem definir
  `OMNI_HYPERGRAPH_ALLOW_ROOTS` (separado por `:`/`os.pathsep`) explicitamente;
  isso é configuração de operador confiável, não input de runtime.
- Se o manifesto não existir, o MCP carrega, mas marca
  `manifest_verified=false` e adiciona aviso; manifesto existe mas não cobre o
  JSON, ou o hash não confere, é erro.
- O JSON tem ~35 MB e ~47 mil nós; o servidor carrega uma vez por processo e
  indexa em memória. O CLI carrega a cada chamada. Não há cache persistente.
- O resumo inclui `coverage`: nós com `sha256`, `oid` e `last_modified` não
  vazios. O snapshot público atual tem 0/47.578 `sha256`, 0/47.578 `oid` e
  63/47.578 `last_modified`; o MCP reporta isso e adiciona o aviso
  `node_sha256_coverage_zero`. O manifesto garante os arquivos do pacote, não
  hashes por nó; não trate cobertura zero como invólucro de conteúdo.
- O conteúdo dos arquivos não está no grafo; só metadados de repositório/arquivo.
- O CLI `--cli check` mostra o caminho absoluto; as tools MCP não expõem
  caminho, apenas status/contagens.

## Toolset MCP (todas read-only)

| Tool | Entrada | Saída |
|---|---|---|
| `hypergraph_summary` | — | contagens, snapshot HF, tipos de nós/arestas, `manifest_verified`, `stats_match`, avisos |
| `hypergraph_search` | `query`, `limit` (1–200), `node_type` opcional (`hf_repo`/`hf_file`), `hf_type` opcional (`model`/`dataset`/`space`) | resultados resumidos (id/type/label/repo_id/repo/hf_type/format/size/private) |
| `hypergraph_neighbors` | `node_id`, `limit` (1–200) | arestas `contains`/`same_repo_id` com nó oposto, direção e resumo |
| `hypergraph_repo` | `repo_id` (bare, ex. `fabricioslv/gems-prize-geodawn`), `include_files` (default true), `max_files` (0–5000) | nós de repositório (model/dataset quando duplicado), arquivos, aliases `same_repo_id`, `total_files`, `truncated` |
| `hypergraph_file` | `node_id` de arquivo | nó de arquivo, repo pai e arestas entrantes |
| `hypergraph_check` | — | validação/verificação do carregamento e status |

Observações:

- `hypergraph_repo` espera o **repo_id bare** (`author/name`), não o nome
  curto. Para `fabricioslv/gems-prize-geodawn`, existe um nó modelo e um nó
  dataset; ambos são retornados com o alias `same_repo_id`.
- `hypergraph_file` aceita o id completo
  (`hf:model:author/name::file.ext`), não um caminho.
- Busca é case-insensitive e cobre id/label/repo_id/repo/format/tags; não é
  busca semântica nem conteúdo.
- O servidor carrega o grafo preguiçosamente na primeira tool; se o arquivo/
  manifesto for inválido, a tool retorna `{"ok": false, "error": ...}` em vez
  de dados vazios silenciosos.

## CLI

```bash
cd /content/omnimind-native

python3 mcp/omnimind_hypergraph_mcp.py --cli check
python3 mcp/omnimind_hypergraph_mcp.py --cli summary
python3 mcp/omnimind_hypergraph_mcp.py --cli search 'gems-prize-geodawn' --limit 20
python3 mcp/omnimind_hypergraph_mcp.py --cli neighbors 'hf:model:fabricioslv/gems-prize-geodawn' --limit 50
python3 mcp/omnimind_hypergraph_mcp.py --cli repo 'fabricioslv/gems-prize-geodawn' --max-files 100
python3 mcp/omnimind_hypergraph_mcp.py --cli file 'hf:model:fabricioslv/erika-qwen3-4b-mobile-gguf::.gitattributes'
```

Saída é JSON. Códigos: `0` OK, `2` uso/argumento, `3` grafo inválido/falha
(não encontrado, fora das raízes, hash, privado, schema/estatísticas).

Flags úteis: `--graph PATH` (fora do padrão), `--limit N`, `--max-files N`,
`--node-type`, `--hf-type`, `--no-files` (repo).

Exemplo de verificação esperada (resumo): `manifest_verified: true`,
`stats_match: true`, `counts.nodes: 47578`, `counts.files: 47488`,
`counts.repos: 90`, `counts.unique_repo_ids: 89`,
`counts.duplicate_repo_id_groups: 1`, `counts.same_repo_id_edges: 1`,
`counts.edges: 47489`, `coverage.sha256_nonempty: 0`,
`coverage.oid_nonnull: 0`, e o aviso de cobertura zero de sha256 (esperado
nesse snapshot; o manifesto cobre os arquivos do pacote).

## Configuração como MCP stdio

Hermes/Cline: adicione um servidor separado (não é necessário mexer no
`omnimind_state_mcp`):

```json
{
  "mcpServers": {
    "omnimind-hypergraph": {
      "command": "python3",
      "args": ["/content/omnimind-native/mcp/omnimind_hypergraph_mcp.py"],
      "env": {
        "OMNI_HYPERGRAPH_JSON": "/tmp/data/avmm/hg-public/hypergraph-public.json"
      }
    }
  }
}
```

Se o grafo estiver em outra raiz pública verificada, inclua essa raiz em
`OMNI_HYPERGRAPH_ALLOW_ROOTS`. Não aponte para dados privados: a fase privada
precisa de um MCP/token/approval/sanitização próprios.

## Testes e verificação

```bash
cd /content/omnimind-native
python3 -m pytest tests/test_omnimind_hypergraph_mcp.py -q
python3 mcp/omnimind_hypergraph_mcp.py --cli check
python3 mcp/omnimind_hypergraph_mcp.py --cli search 'fabricioslv/gems-prize-geodawn' --limit 20
```

Testes cobrem: contagens/aliases, busca, vizinhança, repo/arquivo, manifesto
ausente (aviso), manifesto com arquivo faltante (recusa), arquivo do
manifesto alterado (recusa), hash divergente do JSON (recusa), estatísticas
inconsistentes (recusa), cobertura de sha256/oid/last_modified, grafos
privados/locais/revisão pendente (recusa), caminho fora das raízes (recusa)
e códigos de saída do CLI. Não escreve nem altera o grafo.

## Limites

- Metadados públicos do HuggingFace; listagens podem atrasar e o snapshot é
  imutável até regeneração.
- Não substitui a busca vetorial/parquet nem o MCP de estado/kernel.
- Não faz upload/download, não resolve autenticação HF e não inclui conteúdo
  de arquivos.
- Fase privada: não usar este MCP; exigir pipeline separado com token,
  approval, sanitização e permissões explícitas.