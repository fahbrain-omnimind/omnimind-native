# MCP read-only de estado (kernel + SQLite + GGUF + NPZ)

Objetivo: dar ao Hermes/Cline/operador uma interface de **leitura leve** do
estado do OmniMind, sem escrever em kernel, sem reiniciar serviços e sem mutar
SQLite. O MCP é a boca de leitura; o supervisor/audit continuam sendo o ciclo de
vida e a escrita controlada.

## Ferramentas (todas read-only)

| Tool | Entrada | Saída | Segurança |
|---|---|---|---|
| `kernel_state(path="")` | caminho opcional | JSON do estado (`tryte_6_value`, `seq`, `writes`, `trits`, `schema`) ou erro | só leitura; `/proc` ou arquivo simulado |
| `kernel_sources()` | — | candidatos (`/proc` vs `runtime_config/kernel_ternary`), kind proc/simulated/missing | só metadados |
| `sqlite_tables(db_path="")` | caminho (default gemelo) | tabelas/views + colunas | SQLite `mode=ro` |
| `sqlite_query(db_path, sql, limit=20)` | SQL read-only | colunas, linhas JSON, `truncated` | prefixo `SELECT/WITH/DESCRIBE/SHOW/PRAGMA`; multi-statement recusado |
| `db_integrity(db_path="")` | caminho | `quick_check`, `user_version`, `_migrations` | `mode=ro` |
| `gguf_metadata(path)` | caminho `.gguf` | arquitetura, camadas, hidden/FFN, ctx, heads/KV, rope, params, `size_label` | leitura de header |
| `activation_npz(limit=5, directory="")` | diretório | chaves, shapes, dtype, `model`/`ts`/`task`, mean de `vectors` | `np.load(allow_pickle=False)`; sem vetores completos |
| `model_inventory(directory="/content/models")` | diretório (recursivo) | GGUF + dims/params | header only |

## CLI (testado)

```bash
cd /content/omnimind-native

python3 mcp/omnimind_state_mcp.py --cli kernel-sources
python3 mcp/omnimind_state_mcp.py --cli kernel --path /tmp/omnimind/sup_demo3/ternary_state
python3 mcp/omnimind_state_mcp.py --cli sqlite-tables --db data/monitor/sovereign_gemelo_runtime.sqlite
python3 mcp/omnimind_state_mcp.py --cli db-integrity --db data/monitor/sovereign_gemelo_runtime.sqlite
python3 mcp/omnimind_state_mcp.py --cli sql \
  --db data/monitor/sovereign_gemelo_runtime.sqlite \
  --sql "SELECT version, name FROM _migrations ORDER BY version" --limit 50
python3 mcp/omnimind_state_mcp.py --cli gguf \
  --path /content/models/erika-qwen38-q4_k_m/erika-qwen38-27b-uncensored-agentic-Q4_K_M.gguf
python3 mcp/omnimind_state_mcp.py --cli activations --limit 5
python3 mcp/omnimind_state_mcp.py --cli models --models-dir /content/models
```

## Como usar como MCP stdio

```bash
python3 mcp/omnimind_state_mcp.py
```

Exemplo de cliente (ajuste ao formato da versão instalada):

Cline (`.cline/mcp.json` ou config global):

```json
{
  "mcpServers": {
    "omnimind-state": {
      "command": "python3",
      "args": ["/content/omnimind-native/mcp/omnimind_state_mcp.py"],
      "env": {
        "OMNI_GEMELO_DB": "/content/omnimind-native/data/monitor/sovereign_gemelo_runtime.sqlite"
      }
    }
  }
}
```

Hermes: configure o servidor stdio no seu arquivo/config de MCP (procure
`mcp` em `hermes --help`/docs do instalado). O servidor não usa rede; só stdio.

## Modelo real (27B)

- Arquivo: `erika-qwen38-27b-uncensored-agentic-Q4_K_M.gguf` (16,81 GB).
- Arquitetura `qwen35` (Qwen3.5), **65 camadas**, hidden **5120**, FFN **17408**,
  24 heads / 4 KV, rope 64, contexto **262144**, 866 tensores, **~27.321B**
  params, `size_label` 27B, Q4_K_M.
- Não é 8B: o repo HF não tem Q4_K_M 8B (há 4B mobile, 9B Qwythos e o 27B Q4_K_M).
- A malha upstream `omnimind-psychoanalytic-mesh` é 464D (entradas 64/32), não um
  vetor de 5120; para steering exigiria projeção/expansão explícita.

## Contenção e limites de acesso (hardening)

- Raízes permitidas por padrão: repo, `/content/models`, `/proc` (leitura do
  kernel). Override: `OMNI_STATE_ALLOWED_ROOTS` (caminhos separados por
  `os.pathsep`). `OMNI_STATE_ALLOW_ANY_PATH=1` só em ambiente confiável/isolado.
- Caminhos são resolvidos (`resolve`, segue symlinks) e comparados às raízes;
  caminho fora da allowlist é rejeitado. Vale para SQLite/GGUF/NPZ/kernel.
- SQLite: `mode=ro`; SQL só `SELECT/WITH/DESCRIBE/SHOW/PRAGMA`; multi-statement
  recusado; cap de 1000 linhas (`limit_applied`).
- NPZ: no máximo 50 arquivos e 512 MB cada; `allow_pickle=False`; só resumo
  (formas/dtype/mean), nunca vetores completos.
- GGUF: leitura de header apenas; não carrega tensores.
- `omnimind_hf_mcp.py` (parquet/DuckDB) é study-only e tem caveats de
  path/SQL arbitrário; não exponha multiusuário até endurecer. O MCP de estado
  acima é o recomendado para leitura leve.

## Limites

- O MCP não infere nem extrai hidden states. Isso é `llama-server` + `cb_eval`
  (patch em `omni_worker/vendor/llama_cb_eval.patch`) e o servidor de ativações.
- SQLite read-only pode falhar se o arquivo estiver em WAL com permissões
  restritas; nesse caso use o caminho do supervisor ou uma cópia.
- NPZ retorna formas/resumo, não os vetores completos (evita derrubar centenas de
  MB por tool call).
- O kernel `simulated` é echo, não prova de registrador de kernel; para auditoria
  real use i5 com módulo ou guest QEMU com o módulo (`proc`).