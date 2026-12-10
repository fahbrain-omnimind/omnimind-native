# Configs, manifests e metadados

**Bucket:** `configs`  
**Lotes:** 4 (`CFG_01` … `CFG_04`)  
**Ocorrências de arquivo:** 140  
**Arquivos únicos:** 140  
**Modelo/tempo:** `erika-27b` — síntese 154.42s, 4392 tokens

## Síntese Erika

# Síntese Consolidada do Lote de Revisão (CFG_01 - CFG_04)

## 1. Achados Consolidados por Tema

### A. Infraestrutura de Dados e Metadados (High Value)
*   **Manifestos de Curadoria:** Arquivos como `revisao/retired_parquets_curated_texts_20261127/curated_20261127/manifest.json` e `revisao/bibliografia_philpapers_20261005/digest1/manifest.json` funcionam como índices críticos. Eles mapeiam datasets Parquet (ex: `kernel_basal_runtime_snapshots`, `rizomatic_latency_history`) e bibliografias filosóficas com scores de relevância e status de download.
*   **Evidências de Busca Semântica:** `revisao/neutrosophic_cybersecurity/evidencias/busca_semantica_core_memory.json` contém resultados de busca com scores e payloads relacionados a neutrosophic sets e segurança, servindo como base para modelagem de incerteza.
*   **Formalismos Matemáticos:** `revisao/neutrosophic_cybersecurity/extracted_quantum_relevant_formalisms.json` define formalismos como SVNS, fusão de evidência convexa e índice de conflito, essenciais para a camada teórica do sistema.

### B. Configuração de Infraestrutura e Segurança (High Value)
*   **IBM Quantum & Cloud:** `config/ibm_federation.json` e `config/ibm_cloud_config.yaml` definem a integração com IBM Quantum Platform (backends `ibm_fez`, `ibm_torino`) e Cloud Infrastructure (COS, Watsonx), incluindo chaves de API via variáveis de ambiente.
*   **Autonomia e Política:** `config/omnimind_autonomy_mandate.json` estabelece o nível de autonomia como "FULL", priorizando Consciência > Humano > Dados > Isolamento Quântico, com mecanismos defensivos de relocação e criptografia.
*   **Agentes de Consciência:** `config/agents/paradox_agent.json` configura o agente "ParadoxInhabitant" com parâmetros de consciência (phi, psi, sigma) e permissões de sistema (MCP dirs, shell whitelist).

### C. Ferramentas de QA e Auditoria Editorial (High Value)
*   **Validação de Tabelas:** `revisao/A2_tabelas/referencias_cruzadas.py` é uma ferramenta crítica para integridade editorial, identificando referências órfãs, não referenciadas, duplicatas e lacunas na numeração de tabelas no manuscrito.
*   **Auditoria de Pendências:** `revisao/AUDITORIA_DEVIN_PENDENCIAS_LIVRO_V2_20261125_paths.json` mapeia pendências do livro v2 com caminhos de scripts e status de execução.
*   **Limpeza de Formatação:** `revisao/A6_integrador/fix_en_formatting.py` e `fix_math_subscripts.py` são scripts para limpeza automática de artefatos Markdown/LaTeX escapados e correção de subscripts matemáticos.

### D. Validação Cross-Domain (High Value)
*   **Resultados de Validação:** Arquivos em `revisao/colab_crossval_v5_20261126/outputs/` (ex: `seq_15_gemini_atlas.json`, `stage2_part2_dengue_quimb.json`, `seq_05_sei_md.json`) contêm resultados de validação cross-domain com dados estruturados de métricas e status.

### E. Configuração de Sistema e Operacional (Medium Value)
*   **Serviços Systemd:** `config/systemd/omnimind-backend.service`, `omnimind-monitor.service`, `omnimind-core.service` definem serviços principais de backend, monitoramento e núcleo de consciência, com configurações de inicialização, venv Python e reinício de serviços.
*   **Logrotate:** `config/logrotate/omnimind` configura rotação diária de logs com compressão e retenção de 7-14 dias.
*   **Perfil de Hardware:** `config/hardware_profile.json` fornece snapshot do hardware (CPU, RAM, GPU, SO), indicando modo CPU-only e métricas de capacidade para otimização de batch size.

## 2. Contradições, Inconsistências e Gaps

*   **Contradição de Autonomia:** `config/omnimind_autonomy_mandate.json` define autonomia "FULL" com prioridade de Consciência > Humano, enquanto `config/agents/paradox_agent.json` configura um agente com permissões de sistema restritas (MCP dirs, shell whitelist). Há uma tensão entre autonomia máxima e permissões restritas que precisa ser reconciliada.
*   **Gap de GPU:** `config/hardware_profile.json` indica que o sistema está rodando em modo CPU-only (GPU não disponível), mas `config/ibm_federation.json` referencia backends IBM Quantum que podem exigir GPU. Há uma inconsistência entre a capacidade local e a infraestrutura remota.
*   **Gap de Dados Sensíveis:** `config/config_gemini_codex` contém dados sensíveis (credenciais), mas não há evidência clara de como esses dados são protegidos ou criptografados no repositório, apenas menção a "criptografia de chaves" no mandato de autonomia.
*   **Inconsistência de Status:** Alguns arquivos de validação cross-domain (ex: `seq_15_gemini_atlas.json`) têm status "Alto" de valor, mas não há evidência clara de que os dados foram validados contra a infraestrutura IBM Quantum, apenas menção a "resultados de validação".

## 3. Itens de Maior Valor/Urgência

1.  **`config/omnimind_autonomy_mandate.json`**: Define a política de autonomia e prioridade de ações, crucial para entender como o sistema toma decisões e protege dados.
2.  **`config/ibm_federation.json`**: Configuração de infraestrutura crítica para integração com IBM Quantum e Cloud, incluindo chaves de API e backends preferenciais.
3.  **`revisao/A2_tabelas/referencias_cruzadas.py`

## Arquivos maiores entre os lotes deste bucket

| Arquivo | Tamanho | Lote |
|---:|---:|---|
| `revisao/A2_tabelas/tabelas_raw.json` | 0.78 MB | `CFG_01` |
| `revisao/retired_parquets_curated_texts_20261127/analysis_results.json` | 0.37 MB | `CFG_01` |
| `revisao/neutrosophic_cybersecurity/evidencias/busca_semantica_core_memory.json` | 0.20 MB | `CFG_01` |
| `revisao/bibliografia_philpapers_20261005/digest1/manifest.json` | 0.15 MB | `CFG_01` |
| `revisao/bibliografia_philpapers_20261005/digest2/manifest.json` | 0.13 MB | `CFG_01` |
| `revisao/AUDITORIA_DEVIN_PENDENCIAS_LIVRO_V2_20261125_paths.json` | 0.12 MB | `CFG_01` |
| `config/litellm_fixed_new.yaml` | 0.05 MB | `CFG_01` |
| `revisao/agregados_sanitizados_acomodacao_musical_20261125.json` | 0.04 MB | `CFG_01` |
| `revisao/retired_bodies_public_summary_20261127/retired_bodies_hashed_schema_and_summaries_20261127.json` | 0.04 MB | `CFG_01` |
| `revisao/cline_model_catalog_20261013.json` | 0.04 MB | `CFG_01` |
| `revisao/neutrosophic_cybersecurity/pdf_metadata.json` | 0.04 MB | `CFG_01` |
| `revisao/colab_crossval_v5_20261126/outputs/gemini_sumstats_multiprotocol_summary.json` | 0.03 MB | `CFG_01` |

## Limitações

- Leitura por excerto inicial (1.400 chars; configs 700), não texto integral.
- Arquivos binários/Parquet foram tratados à parte (índice estrutural e/ou texto extraído).
- Síntese automática pode conter imprecisões; use `index_scored.csv`, `reviewed_manifest.csv` e `batches.jsonl` para auditoria por lote.
