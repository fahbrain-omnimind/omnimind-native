# Seleção do acervo Hugging Face (matemática + vetorizado)

> **STATUS: BASE / RASCUNHO — não finalizado.** O inventário e a seleção são
> base; a ingestão/índice é pendente.

**Data:** 2026-12-10
**Escopo:** os três repositórios fornecidos pelo usuário. A regra é baixar
só o núcleo matemático/vetorizado, não os 15 GB do acervo geral.

## Inventário e seleção

| Repositório | Entradas | Tamanho | Baixado | Observação |
|---|---:|---:|---:|---|
| `fabricioslv/omnimind-neuro-nano-01-12-parquets` | 7 (6 arquivos) | 94.871.342 B | 6 arquivos / 94.871.342 B | chunks Parquet 56.402.228; FAISS 37.225.005; sínteses HERMES/KILO; PROVENANCE/.gitattributes |
| `fabricioslv/omnimind-acervo-livros` | 34 | 15.004.390.185 B (~15 GB) | 1 manifesto / 86.077.440 B | só metadados; tarballs/parquets de 15 GB não baixados |
| `fabricioslv/neuro-system-engineering-mathematics` | 896 arquivos | 2.217.120.866 B (~2,2 GB) | 32 arquivos / 151.580.156 B (~152 MB) | núcleo de matemática: gráficos, manuscript, processed, PDFs Kaplan/Kreyszig, artigo ScienceDirect |

Total selecionado: **39 arquivos / 332.528.938 bytes (~0,33 GB)**.

O manifesto do acervo tem 1.177 documentos e 556.858 chunks. A busca por
termos de matemática encontrou 84 documentos, concentrados em
`129_livros_fundamentais`, `180_obras_cientificas`, `lote2_papers_zenodo`,
`lote4_bioelectronics` e `lote3_livros_datasets`. Isso é catálogo, não
conteúdo baixado; os PDFs/parquets correspondentes continuam no repo de 15 GB.

O repo de matemática tem 896 arquivos; a seleção por palavras
`math/matematic/calculus/kreyszig/kaplan/graph_math/graphs_rich/manuscripts/processed`
levou a 32 arquivos. Inclui:

- `graph_math/` (índice, GEXF/GraphML/JSON, unit/papers, hypergraph);
- `graphs_rich/` (índices, embeddings 384, grafos, conceitos, hypergraph);
- `manuscripts/livro_vfinal.md`;
- `processed/` (`chunks.jsonl` 56.067.271 B, `embeddings_384.npy`
  23.635.328 B, índices/hypergrafos);
- Kaplan Advanced Calculus (PDF 26.740.871 B + texto 1.285.355 B),
  Kreyszig Advanced Engineering Mathematics (22.644.149 B) e um artigo
  ScienceDirect de matemática/IA (792.919 B).

## Onde ficou

```
/tmp/data/avmm/hg-public/
  acervo_livros_manifest.sqlite
  fabricioslv/omnimind-neuro-nano-01-12-parquets/...
  fabricioslv/neuro-system-engineering-mathematics/...
```

`/tmp` pode ser limpo no reboot; se precisar persistir, copie para um diretório
de dados do VM e atualize `OMNIMIND_HF_DATA_DIR`/ingestão. O
`omnimind-hf` aponta para `/tmp/data/avmm/hg-public` por enquanto.

## Reproduzir

```bash
bash -c 'source /content/load_secrets.sh 2>/dev/null; \
  python3 scripts/fetch_hf_math_subset.py --dry-run'
bash -c 'source /content/load_secrets.sh 2>/dev/null; \
  python3 scripts/fetch_hf_math_subset.py'
```

O script usa `HF_TOKEN`, grava 0600 e pula arquivos já presentes com tamanho
> 0. Ele não baixa tarballs de 15 GB nem parquets inteiros do acervo.

## Consultar o manifesto do acervo

```sql
SELECT id_documento, nome_arquivo, titulo, autor, categoria,
       formato, tamanho_bytes, total_chunks, status_processamento
FROM documentos
WHERE lower(COALESCE(titulo,'')) LIKE '%math%'
   OR lower(COALESCE(nome_arquivo,'')) LIKE '%math%'
   OR lower(COALESCE(titulo,'')) LIKE '%matematic%'
   OR lower(COALESCE(nome_arquivo,'')) LIKE '%matematic%'
ORDER BY tamanho_bytes DESC
LIMIT 100;
```

O arquivo tem tabelas `documentos` e `chunks_metadados`. Para PDF/Parquet
real, selecione o arquivo/lote específico; não baixe o acervo inteiro.

## Política público/privado

- Estes repos são privados e foram consultados na VM com o token HF. Os
  arquivos baixados ficam locais e **não** são versionados no Git.
- Nada é publicado/uploadado sem aprovação explícita. Ao publicar, sanitize
  caminhos/segredos/PHI, confirme a licença dos itens e só então exponha o
  acervo público.
- O repo `omnimind-native` continua privado/base; estes documentos são
  `BASE`, não finais.
- `mathematics_neuro_engineer` ainda não foi localizado por esse nome; se for
  um repositório privado/renomeado, informe o URL exato para selecionar.

## Ingestão/índice (pendente)

Baixar não é o mesmo que indexar. Próximos passos:

1. validar os Parquet/`chunks.jsonl`/embeddings com `omnimind-hf`/DuckDB/
   pyarrow; 
2. criar/atualizar o índice vetorial do núcleo de matemática;
3. checar duplicidade e cobertura dos chunks;
4. só então usar o agente de auditoria para ver gaps/avaliações.
