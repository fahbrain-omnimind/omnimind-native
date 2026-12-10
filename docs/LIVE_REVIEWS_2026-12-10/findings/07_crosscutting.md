# Crosscutting — qualidade de dados, governança e lacunas

## 1. Correções de formato (índice vs. conteúdo)

| Tipo | Arquivos | Observação |
|---|---:|---|
| Parquet disfarçado de `.md` | 278 | Todos em `docs/`; schema `line_number:int64; content:string`; 31.831 linhas; 2,58 MB de texto extraído |
| ZIP/Docx/XLSX (inclui `.pt`) | 15 | Pesos e documentos Office |
| Binários não decodificáveis | 8 | `.md` corrompidos/encoded; fora da leitura textual |
| PNG | 6 | Imagens |
| Latin-1 | 2 | Textos legíveis após fallback |

**Impacto:** 278 relatórios eram invisíveis para leitura por extensão; o texto foi recuperado e 96 dos maiores foram lidos em lotes `PRQ_*`. Os outros 182 seguem apenas indexados (schema/linhas).

## 2. Runtime: JSON vs. Markdown vs. Parquet

- **4.884 JSON** (174,2 MB), com **3.234 eventos de caçada autônoma Ogum** (`hunt_id`/`trigger_event`/`ogum_state`) e **574** com `summary`; 1 erro de parse.
- **2.050 `.md`**: 278 são Parquet; o restante é texto (muito pequeno, média ~2,5 KB).
- **96 md textuais** lidos em `RNT_*`; **96 Parquet** lidos por texto extraído em `PRQ_*` (sobreposição com `RUN_*` reduz os únicos a 246).
- Faixa temporal dos JSON: 2026-02-18 a 2026-12-10 (mtime/nome pode divergir).

**Leitura:** o bucket runtime é majoritariamente telemetria de segurança/automação (Ogum), não narrativa analítica. Prioridade alta deveria ir para os relatórios com `summary`/audit, não para os eventos Ogum.

## 3. Configurações e serviços

- 78 arquivos em `config/` (203 KB): 18 unit files systemd (11 `Restart=always`, 6 `on-failure`, 1 sem `Restart`), 22 JSON, 15 YAML, 4 txt, 2 ini, 2 toml, 2 conf, etc.
- `config/omnimind_autonomy_mandate.json` define autonomia `FULL` e prioridade Consciência > Humano > Dados > Isolamento Quântico; `config/security/privileged_commands.yaml` e `dlp_policies.yaml` são os pontos de senha/DPII mais sensíveis.
- 140 arquivos de config/código de `revisao/` foram incluídos nos lotes `CFG_*` (amostra de 39 por lote).

**Risco:** autonomia `FULL` + comandos privilegiados + DLP é uma combinação de governança crítica; recomenda-se revisar manualmente as políticas antes de qualquer execução.

## 4. Proliferação de versões

- O livro-mãe tem pelo menos 6 versões DOCX (`livro_vfinal_revisao2`, `limpo_v2PT`, `revisao`, `clean_v2_EN`, `limpo_PT`, `clean_EN`) além das versões MD/EN/PT em `A6_integrador` e `A1_gramatica`.
- Isso cria risco de drift de versão e de citação equivocada; recomenda-se um manifesto canônico com hash e data por versão.
- Há 25 grupos de MD idênticos (50 arquivos) por SHA-1, inclusive variações de caixa em `reports_runtime`.

## 5. Cobertura e prioridades

- 875/8.014 arquivos lidos por excerto (10,9%); 187/187 de prioridade `high` cobertos.
- Menor cobertura: runtime 246/6.934 (3,5%), estudo 171/363 (47,1%), análise 96/202 (47,5%), chunks 84/163 (51,5%).
- 7.139 arquivos permanecem apenas no índice; a maior parte é baixa prioridade (telemetry, chunks, txt, códigos).

## 6. O que não foi feito / não verificado

- Não foi lido texto integral de todos os arquivos nem executado código; recomenda-se reprodução dos números-chave nos fontes.
- Sínteses automáticas podem conter referências inexistentes (9 em obras, 1 em txt); estão marcadas com ⚠️.
- Não há verificação independente de números científicos (Φ, PPV sismológico, etc.) além do que os relatórios afirmam.
- O live não foi modificado; não houve commit/push.

## 7. Próximos passos sugeridos

1. Revisão manual das políticas de autonomia/DLP/privileged commands.
2. Canonizar versões do livro e gerar manifesto de hashes.
3. Tratar os 8 `.md` binários e os 182 Parquet não lidos.
4. Aprofundar os 106 arquivos de análise e 192 de estudo de baixa cobertura, se o objetivo for auditoria exaustiva.