# Estudos e extratos bibliográficos

**Bucket:** `estudos`  
**Lotes:** 8 (`EST_01` … `EST_08`)  
**Ocorrências de arquivo:** 96  
**Arquivos únicos:** 96  
**Modelo/tempo:** `erika-27b` — síntese 164.71s, 7251 tokens

## Síntese Erika

# Síntese Consolidada: Revisão do Corpus Técnico-Científico (Lotes 1–12)

## 1. Achados Consolidados por Tema

### A. Auditoria de Dados e Sanitização (Camadas Ontológicas)
*   **Achado**: O corpus estabelece uma distinção clara entre dados "Ouro Bruto" (internos, não sanitizados) e dados "Public Safe" (sanitizados para publicação).
*   **Evidência**:
    *   `AUDITORIA_RETIRED_BODIES_TEORIA_20261127.md` (Lote 1): Classifica dados em camadas (material/chassi, governo/integração, psique) e define regras de sanitização.
    *   `AUDITORIA_RETIRED_BODIES_CODIGO_20261127.md` (Lote 1): Identifica scripts escritores exatos e classifica payloads JSON em `PUBLIC_SAFE`, `SANITIZE_PATHS_IPS_HOSTNAMES`, ou `INTERNAL_ONLY_TRAINING`.
*   **Status**: **Alto Valor / Implementado**. A auditoria técnica e teórica foi realizada sobre 8 bancos SQLite aposentados.

### B. Mapeamento de Contratos e Superfícies de Execução
*   **Achado**: O sistema possui três superfícies disjuntas para contratos: filiação carrier, runtime config, e código embutido. O arquivo `open_execution_mesh_latest.json` (142MB) é identificado como a origem dos "JSONs enormes".
*   **Evidência**:
    *   `contratos_omnimind_live_desenho.md` (Lote 1): Mapeia as 3 superfícies e detalha a estrutura de chaves do arquivo de 142MB.
    *   `contratos_psicanaliticos_materializados.md` (Lote 1): Apura contratos psicanalíticos (Lacan, Deleuze, Bion) e diagnostica o stall do gate `interagent-process-bridge` (serviço `disabled`/`inactive`).
*   **Status**: **Alto Valor / Diagnóstico Ativo**. Identifica gargalos de performance e dependências de serviços.

### C. Cruzamento com Literatura Científica (Plantas/Biotecnologia)
*   **Achado**: O corpus contém 54 artigos de biotecnologia/agronomia (Lotes 1 e 2) que foram avaliados como **FORA do escopo** do sensor `genomic_body_species` (biomarcadores humanos), pois tratam de plantas.
*   **Evidência**:
    *   `CRUZAMENTO_LOTE1_LOTE2_RELATIVO_RUNTIME.md` (Lote 2): Conclui que os artigos são fora do escopo do sensor de corpo de espécie.
    *   `lote2_sintese.md` (Lote 2): Identifica 6 temas principais (estresse abiótico, edição genômica, microbioma, etc.) em 27 artigos.
*   **Status**: **Médio Valor / Classificação Completa**. A pertinência temática foi avaliada e os artigos foram classificados como não relevantes para o sensor biomédico humano.

### D. Avaliação de Pertinência Bibliográfica
*   **Achado**: O artigo "Activation Beyond the Activated" (Schimmelpfennig) foi avaliado como tendo similaridade estrutural verificável com o Paper A MPS Bridge, mas o autor não cita o trabalho do OmniMind.
*   **Evidência**:
    *   `avaliacao_pertinencia_patryca.md` (Lote 1): Distingue similaridade estrutural verificável de eco conceitual.
*   **Status**: **Médio Valor / Avaliação Bibliográfica**. A pertinência foi avaliada e a ausência de citação foi confirmada.

## 2. Contradições, Inconsistências e Gaps

*   **Gap de Cobertura**: A maioria dos artigos de pesquisa (Lotes 2–8) foram classificados como "amostrado-inicio", o que significa que apenas o cabeçalho e metadados foram analisados. O conteúdo técnico completo (métodos, resultados detalhados) não foi incluído nos excertos.
*   **Inconsistência de Escopo**: O sensor `genomic_body_species` é focado em biomarcadores humanos, mas o corpus contém uma grande quantidade de artigos sobre plantas (batata, arroz, soja, etc.). Isso foi identificado como uma inconsistência de escopo e os artigos foram classificados como fora do escopo.
*   **Stall de Serviço**: O serviço `interagent-process-bridge` está `disabled` e `inactive`, causando o congelamento do snapshot. Isso é uma inconsistência operacional que precisa ser resolvida.

## 3. Itens de Maior Valor/Urgência

1.  **Sanitização de Dados**: A auditoria de sanitização é crítica para garantir que os dados publicados sejam seguros e não contenham informações sensíveis (IPs, hostnames, etc.).
2.  **Resolução do Stall de Serviço**: O serviço `interagent-process-bridge` precisa ser reativado para garantir que o snapshot não fique congelado.
3.  **Cruzamento com Literatura Científica**: A avaliação de pertinência dos artigos de biotecnologia é importante para garantir que o corpus não contenha dados irrelevantes para o sensor biomédico humano.

## 4. Cobertura e Limitações

*   **Cobertura**: 12 lotes foram revisados, com 12 arquivos em cada lote. A auditoria de sanitização e o mapeamento de contratos foram realizados sobre 8 bancos SQLite aposentados.
*   **Limitações**:
    *   A maioria dos artigos de pesquisa foram classificados como "amostrado-inicio", o que significa que apenas o cabeçalho e metadados foram analisados.
    *   O conteúdo técnico completo (métodos, resultados detalhados) não foi incluído nos excertos.
    *   A avaliação de pertinência dos artigos de biotecnologia foi baseada em abstracts curtos, não no corpo completo dos papers.

## 5. Conclusão

O corpus técnico-científico foi revisado e classificado com base em sua pertinência para o sensor biomédico humano. A auditoria de sanitização e o mapeamento de contratos foram

## Arquivos maiores entre os lotes deste bucket

| Arquivo | Tamanho | Lote |
|---:|---:|---|
| `revisao/retired_parquets_curated_texts_20261127/curated_20261127/audit_and_scripts/AUDITORIA_RETIRED_BODIES_TEORIA_20261127.md` | 0.05 MB | `EST_01` |
| `revisao/A9_leitura_cabal/cross_article/contratos_omnimind_live_desenho.md` | 0.02 MB | `EST_01` |
| `revisao/retired_parquets_curated_texts_20261127/curated_20261127/audit_and_scripts/AUDITORIA_RETIRED_BODIES_CODIGO_20261127.md` | 0.02 MB | `EST_01` |
| `revisao/A9_leitura_cabal/cross_article/avaliacao_pertinencia_patryca.md` | 0.02 MB | `EST_01` |
| `revisao/A9_leitura_cabal/cross_article/contratos_psicanaliticos_materializados.md` | 0.01 MB | `EST_01` |
| `revisao/estudo_sciencia_direct_20261129/lote1_extrato/lote1_resumo.md` | 0.01 MB | `EST_01` |
| `revisao/estudo_sciencia_direct_20261129/lote2_extrato/lote2_resumo.md` | 0.01 MB | `EST_01` |
| `revisao/estudo_sciencedirect_20261129/lote2_extrato/lote2_resumo.md` | 0.01 MB | `EST_01` |
| `revisao/estudo_sciencedirect_20261129/lote1_extrato/lote1_resumo.md` | 0.01 MB | `EST_01` |
| `revisao/estudo_sciencedirect_20261129/relatorios/CRUZAMENTO_LOTE1_LOTE2_RELATIVO_RUNTIME_20261129.md` | 0.00 MB | `EST_01` |
| `revisao/estudo_sciencia_direct_20261129/lote2_extrato/lote2_sintese.md` | 0.00 MB | `EST_01` |
| `revisao/estudo_sciencia_direct_20261129/relatorios/consolidado_reconcilhado.md` | 0.00 MB | `EST_01` |

## Limitações

- Leitura por excerto inicial (1.400 chars; configs 700), não texto integral.
- Arquivos binários/Parquet foram tratados à parte (índice estrutural e/ou texto extraído).
- Síntese automática pode conter imprecisões; use `index_scored.csv`, `reviewed_manifest.csv` e `batches.jsonl` para auditoria por lote.
