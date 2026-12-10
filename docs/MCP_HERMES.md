# MCPs no Hermes

Configuração canônica em `~/.hermes/config.yaml`, criada com `hermes mcp add`
(e não editada à mão). Todos os três servidores estão habilitados.

| Servidor | Comando | Ambiente | Ferramentas |
|---|---|---|---|
| `omnimind-state` | `python3 /content/omnimind-native/mcp/omnimind_state_mcp.py` | — | 8 |
| `omnimind-hypergraph` | `/opt/omnimind-mcp-venv/bin/python /content/omnimind-native/mcp/omnimind_hypergraph_mcp.py` | `OMNI_HYPERGRAPH_JSON=/tmp/data/avmm/hg-public/hypergraph-public.json`; `OMNI_HYPERGRAPH_ALLOW_ROOTS=/tmp/data/avmm/hg-public` | 6 |
| `omnimind-hf` | `/opt/omnimind-mcp-venv/bin/python /content/omnimind-native/mcp/omnimind_hf_mcp.py` | `OMNIMIND_HF_DATA_DIR=/tmp/data/avmm/hg-public` | 4 |

## Por que um venv dedicado

O ambiente do Hermes usa `mcp` 2.x, em que `FastMCP` foi renomeado para
`MCPServer`; os scripts MCP ainda usam a API v1 (`mcp.server.fastmcp.FastMCP`).
O `/opt/omnimind-mcp-venv` fixa `mcp<2` e inclui `duckdb`, `numpy` e `pyarrow`
para o servidor HF. O `omnimind-state` funciona com o Python do Hermes e pode
ficar no sistema; os outros dois usam o venv.

## Armadilha de configuração

Em `hermes mcp add`, `--env` precisa vir **antes** de `--args`. Se vier depois,
o `--args` (nargs+) absorve `--env` e os pares como argumentos do script; o
servidor sobe sem o ambiente e falha ao conectar. Configuração correta:

```bash
hermes mcp add nome \
  --command /opt/omnimind-mcp-venv/bin/python \
  --env CHAVE=valor \
  --args /caminho/para/servidor.py
```

## Verificação

```bash
hermes mcp list
hermes mcp test omnimind-state
hermes mcp test omnimind-hypergraph
hermes mcp test omnimind-hf
```

O `hermes mcp add` já conecta e lista as ferramentas; o `hermes mcp test` repete
a sondagem. Se um servidor falhar, ajuste comando/args/env e re-adicione; não
edite `config.yaml` à mão.

## Dados e pendências

- `/tmp/data/avmm/hg-public/` contém `hypergraph-public.json` e Parquet
  (`hypergraph-public.parquet`, `hypergraph-public.edges.parquet`); o
  `omnimind-hypergraph` valida o manifesto (47.578 nós, 90 repos).
- `/content/hf_data` está vazio; o `omnimind-hf` aponta para o diretório do
  hipergrafo por enquanto. O acervo `mathematics_neuro_engineer` (vetorizado/
  livros) ainda não foi localizado/downloadado — é pendente.
- Ao adicionar dados reais de Hugging Face, aponte `OMNIMIND_HF_DATA_DIR` para o
  diretório de Parquet e reinicie/reconcilie o MCP.
