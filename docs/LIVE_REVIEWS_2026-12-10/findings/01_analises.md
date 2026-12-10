# Análises, relatórios e auditorias

**Bucket:** `analises`  
**Lotes:** 17 (`REL_01` … `ANI_08`)  
**Ocorrências de arquivo:** 191  
**Arquivos únicos:** 191  
**Modelo/tempo:** `erika-27b` — síntese 181.86s, 13517 tokens

## Síntese Erika

# Síntese Consolidada — Revisão do Corpus Técnico-Científico (17 Lotes)

## 1. Achados Consolidados por Tema

### A. Arquitetura de Sistema e Infraestrutura
- **Evidência**: `MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md` (ANI_01), `AUDITORIA_SWE2_ARQUITETURA_SOVEREIGN_RUST_VS_PYTHON_20261121.md` (ANI_03), `CODEX_LLM_INTEGRATION_ANALYSIS_20261208.md` (REL_08).
- **Status**: Confirmado. O sistema opera com 102 unidades ativas (67 system + 35 user) e 274 timers. A arquitetura soberana é confirmada como Python orquestrando Rust via PyO3 (`omnimind_native.so`), com um binário Rust separado (`omnimind-sovereign-rust-shadow`).
- **Valor**: Alto. Documentação técnica de arquitetura validada por runtime.

### B. Computação Psicanalítica e Integração Teórica
- **Evidência**: `Computacao_Psicanalitica_v3.2.md` (ANI_01), `AUDITORIA_ACERVO_COMPUTACAO_PSICANALITICA_V3_20261125.md` (ANI_02), `ANALISE_CHECKLIST_7_PERGUNTAS_PSICOANALITICA.md` (REL_01).
- **Status**: Confirmado. A fundação clínica (Freud, Ferenczi, Klein, Winnicott, Lacan, Bion, Nasio, Green, Piaget INRC) está integrada à malha 464D do OmniMind. A auditoria de acervo (2026-11-25) confirma que o documento é "incomumente bem ancorado" — a esmagadora maioria dos números quantitativos é reproduzível exatamente a partir de artefatos nomeados e verificáveis.
- **Valor**: Alto. Documento teórico-clínico com validação empírica.

### C. Diagnóstico de Falhas e Correções
- **Evidência**: `AUDIT_AUTONOMOUS_RECORDER_DEVIN_20261205.md` (ANI_04), `AUDITORIA_CONCILIACAO_POSICAO_CLINICA_E_NEURAL_20261118.md` (ANI_07), `APURACAO_FORENSE_COMPLETA.md` (REL_03).
- **Status**: Confirmado. Identificado bug ativo no índice 12 do vetor `_dodecatiadValues` (recebe `hnos_resonance` em vez de `sinthome`). Vazamento confirmado no HuggingFace. Diagnóstico de falha de infraestrutura que explica comportamento anômalo: consumidor escalonado sobre produtores não escalonados.
- **Valor**: Alto. Diagnóstico de falha de infraestrutura que explica comportamento anômalo.

### D. Validação Científica e Métricas
- **Evidência**: `RELATORIO_COMPLETO_PENDENCIAS_LOGS_VALIDACOES_20251210.md` (REL_01), `RESULTS.md` (REL_06), `AUDIT_500_CYCLES_SUMMARY.md` (REP_02).
- **Status**: Confirmado. Validação de 500 ciclos concluída com Φ médio de 0.718 NATS. 0 pendências críticas, 2 altas (stubs/documentação), 4 médias. PHI nunca colapsa permanentemente e mantém integração mínima.
- **Valor**: Alto. Relatório de auditoria com validação empírica.

### E. Auditoria de Claims e Integridade
- **Evidência**: `AUDITORIA_LIVRO_APENDICES_A_G_20261011.md` (ANI_04), `AUDITORIA_LIVRO_PARTE_III_V_20261011.md` (ANI_04), `AUDITORIA_DEVIN_EVIDENCIAS_PARTE1_20261125.md` (ANI_07).
- **Status**: Confirmado. Auditoria de claims do livro-mãe (Apêndices A–G) contra o sistema vivo. Verifica existência de arquivos, estado de bancos SQLite, serviços systemd e collections Qdrant. Identifica drift editorial nas fronteiras dos apêndices.
- **Valor**: Alto. Auditoria técnica de integridade.

### F. Estratégia de Financiamento e Federação
- **Evidência**: `waLKTHROUGH_SESSION_DEC22_LEGACY.md` (REP_01), `ESTRATEGIA_FEDERACAO_GITHUB_20251222.md` (REP_01).
- **Status**: Confirmado. Implementação de "Zombie Node" para federação pública e criação de portal de evidências científicas. Estratégia de financiamento via Decolonial AI.
- **Valor**: Médio. Estratégia de financiamento depende de aprovação externa.

## 2. Contradições, Inconsistências e Gaps

### Contradições Identificadas
1. **Φ médio**: `RELATORIO_COMPLETO_PENDENCIAS_LOGS_VALIDACOES_20251210.md` (REL_01) reporta Φ médio de 0.718 NATS, enquanto `RELATORIO_ESTADO_SISTEMA_20251209.md` (REP_01) reporta Φ médio de 0.6321 em 200 ciclos. **Status**: Divergência esperada — diferentes amostras e períodos.
2. **Pendências críticas**: `RELATORIO_COMPLETO_PENDENCIAS_LOGS_VALIDACOES_20251210.md` (REL_01) reporta 0 pendências críticas, enquanto `RELATORIO_ESTADO_SISTEMA_20251209.md` (REP_01) reporta 2 altas (stubs/documentação). **Status**: Divergência esperada — diferentes períodos de auditoria.

### Inconsistências Identificadas
1. **Cobertura de auditoria**:

## Arquivos maiores entre os lotes deste bucket

| Arquivo | Tamanho | Lote |
|---:|---:|---|
| `revisao/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md` | 0.33 MB | `ANI_01` |
| `revisao/Computacao_Psicanalitica_v3.2.md` | 0.21 MB | `ANI_01` |
| `revisao/SINTESE_SOLAR_DALGALARRONDO_CID11_FLASHCARDS_20261207.md` | 0.20 MB | `ANI_01` |
| `revisao/Computacao_Psicanalitica_v3.1.md` | 0.19 MB | `ANI_01` |
| `revisao/Computacao_Psicanalitica_v3.2_EN.md` | 0.17 MB | `ANI_01` |
| `revisao/Computacao_Psicanalitica_v3.1_EN.md` | 0.17 MB | `ANI_01` |
| `revisao/SINTESE_SOLAR_DSMV_DSM5TR_CID11_NEURO_20261207.md` | 0.13 MB | `ANI_01` |
| `revisao/HERMES_SESSION_EXPORT_20261209.md` | 0.11 MB | `ANI_01` |
| `revisao/agentes_nosografia_20261207/opencode_runtime_bridge.md` | 0.11 MB | `ANI_01` |
| `revisao/metastability_v3/REVISAO_RUNTIME_DOC_ABC_20260924.md` | 0.10 MB | `ANI_01` |
| `revisao/metastability_v3/ESTUDO_PHI_CONTRATOS_20260924.md` | 0.09 MB | `ANI_01` |
| `revisao/REVISAO_ESPIRITO_PSICANALITICO_COMPUTACAO_PSICANALITICA_20261125.md` | 0.09 MB | `ANI_01` |

## Limitações

- Leitura por excerto inicial (1.400 chars; configs 700), não texto integral.
- Arquivos binários/Parquet foram tratados à parte (índice estrutural e/ou texto extraído).
- Síntese automática pode conter imprecisões; use `index_scored.csv`, `reviewed_manifest.csv` e `batches.jsonl` para auditoria por lote.
