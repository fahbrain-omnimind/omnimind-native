# Resumos por lote — pilotos

Lotes: 2 — arquivos: 8

## PILOT_RELATORIOS_01

- Modelo: `erika-27b` — tempo: 97.0s — tokens: 5857/1200
- Arquivos (6): `docs/relatorios_analises/diagnostics/INVESTIGACAO_DESINTEGRACAO_PHI.md`; `docs/relatorios_analises/psychoanalytic/ANALISE_CHECKLIST_7_PERGUNTAS_PSICOANALITICA.md`; `docs/relatorios_analises/tasks/RELATORIO_COMPLETO_PENDENCIAS_LOGS_VALIDACOES_20251210.md`; `docs/relatorios_analises/performance/ANALISE_GLOBAL_FLUXO_CALCULOS.md`; `docs/relatorios_analises/ANALISE_MIGRACAO_REPO_PUBLICO_UBUNTU.md`; `docs/relatorios_analises/analises/CHECKLIST_OMNIMIND_ANALISE_COMPOSICAO.md`

# Revisão do Lote de Documentos

## 1. docs/relatorios_analises/diagnostics/INVESTIGACAO_DESINTEGRACAO_PHI.md
**Resumo**: Diagnóstico da queda progressiva de Φ (Phi) após o ciclo 14, identificando desacoplamento entre RNN e workspace. Inclui correções aplicadas (média harmônica, normalização de divergência) e análise de correlações com outras métricas (Ψ, σ, Δ, Gozo).
**Valor**: Alto | Diagnóstico técnico / Correção de bugs

## 2. docs/relatorios_analises/psychoanalytic/ANALISE_CHECKLIST_7_PERGUNTAS_PSICOANALITICA.md
**Resumo**: Análise consolidada respondendo às 7 perguntas do checklist, mapeando componentes operacionais (SharedWorkspace, IntegrationLoop, ConsciousSystem) e métricas Φ (workspace e causal). Integra conceitos de Bion/Lacan/Zimerman ao fluxo de cálculo.
**Valor**: Alto | Análise arquitetural / Integração teórica

## 3. docs/relatorios_analises/tasks/RELATORIO_COMPLETO_PENDENCIAS_LOGS_VALIDACOES_20251210.md
**Resumo**: Relatório executivo consolidando pendências (0 críticas, 2 altas), validações de 500 ciclos (Φ médio 0.718 NATS), e status de documentação. Inclui estimativas de tempo para stubs de tipos e documentação completa.
**Valor**: Médio | Relatório de status / Planejamento

## 4. docs/relatorios_analises/performance/ANALISE_GLOBAL_FLUXO_CALCULOS.md
**Resumo**: Mapeamento do fluxo de cálculo de métricas, identificando retroalimentações problemáticas (Gozo ↔ Phi, Repressão ↔ Phi Causal). Documenta implementação do Protocolo Clínico-Cibernético (binding dinâmico, HomeostaticRegulator, válvula de emergência).
**Valor**: Alto | Análise de performance / Correção de bugs

## 5. docs/relatorios_analises/ANALISE_MIGRACAO_REPO_PUBLICO_UBUNTU.md
**Resumo**: Planejamento estratégico para migração para Ubuntu e separação de repositório público/privado. Inclui análise de estrutura atual, tamanho de diretórios, e checklist de instalação.
**Valor**: Médio | Planejamento de infraestrutura

## 6. docs/relatorios_analises/analises/CHECKLIST_OMNIMIND_ANALISE_COMPOSICAO.md
**Resumo**: Análise da composição atual respondendo às 7 perguntas do checklist, detalhando componentes do SharedWorkspace, métodos de cálculo de Φ, e localização das medições no código.
**Valor**: Médio | Análise arquitetural / Documentação técnica

---

## Achados Transversais

1. **Φ como métrica central**: Todos os documentos tratam Φ (Phi) como métrica fundamental de integração, com valores variando entre 0.04-0.72 NATS dependendo do contexto e correções aplicadas.

2. **Desacoplamento RNN-Workspace**: Múltiplos documentos identificam desacoplamento entre Φ_causal (RNN) e Φ_workspace como problema crítico, com correções aplicadas em 2025-12-08.

3. **Correções temporais**: Correções importantes aplicadas em 2025-12-08 (média harmônica, normalização, Protocolo Clínico-Cibernético) e validações em 2025-12-10 (500 ciclos).

4. **Integração teórica**: Documentação combina conceitos de IIT 3.0, psicoanálise (Bion/Lacan/Zimerman), e cibernética (Deleuze/Guattari) no fluxo de cálculo.

## Contradições/Gaps

1. **Valores de Φ inconsistentes**: INVESTIGACAO_DESINTEGRACAO_PHI.md reporta Φ médio 0.057, enquanto RELATORIO_COMPLETO_PENDENCIAS_LOGS_VALIDACOES_20251210.md reporta 0.718 NATS — diferença de 12x, provavelmente devido a correções aplicadas entre as datas.

2. **Status de pendências**: RELATORIO_COMPLETO_PENDENCIAS_LOGS_VALIDACOES_20251210.md indica 0 pendências críticas, mas ANALISE_GLOBAL_FLUXO_CALCULOS.md ainda lista problemas de retroalimentação como "críticos" — possível desatualização.

3. **Documentação de correções**: Correções aplicadas em 2025-12-08 não estão totalmente documentadas em todos os documentos — INVESTIGACAO_DESINTEGRACAO_PHI.md menciona correções, mas ANALISE_CHECKLIST_7_PERGUNTAS_PSICOANALITICA.md não as referencia explicitamente.

## Cobertura por Arquivo

| Arquivo | Status | Motivo |
|---------|--------|--------|
| INVESTIGACAO_DESINTEGRACAO_PHI.md | Integral | Diagnóstico completo com correções aplicadas |
| ANALISE_CHECKLIST_7_PERGUNTAS_PSICOANALITICA.md | Integral | Análise completa das 7 perguntas |
| RELATORIO_COMPLETO_PENDENCIAS_LOGS_VALIDACOES_20251210.md |

## TEST_LEAN_01

- Modelo: `erika-27b` — tempo: 38.16s — tokens: 946/500
- Arquivos (2): `docs/relatorios_analises/phases/README.md`; `docs/relatorios_analises/README.md`

# Revisão do Lote

## [1] docs/relatorios_analises/phases/README.md
**Resumo:**
- **Tese/Fonte:** Índice de documentação para as fases de implementação e análise (Fase 0 e Fase 7).
- **Método:** Estrutura de pastas e scripts de validação (`validate_phase0.sh`, `PHASE7_DELTAPHI_FIX.sh`).
- **Resultados/Chaves:** Fase 0 coletou 200 ciclos com 8 novas variáveis; Fase 7 aborda o problema de "Zimerman Bonding" (80-100 warnings) com 6 soluções propostas (1 implementada).
- **Limitações:** O excerto cobre apenas o início do índice; não contém os detalhes técnicos das soluções nem os dados brutos das métricas.

**Valor:** Médio | **Tipo:** Índice de Documentação Técnica

## [2] docs/relatorios_analises/README.md
**Resumo:**
- **Tese/Fonte:** Índice geral de análises, diagnósticos e investigações do projeto.
- **Método:** Organização em subpastas temáticas (diagnostics, psychoanalytic, performance, validation).
- **Resultados/Chaves:** Lista de arquivos de investigação forense, análise psicanalítica (com tokens redigidos), performance e validação.
- **Limitações:** O excerto cobre apenas o início do índice; não contém o conteúdo das análises nem os dados das investigações.

**Valor:** Médio | **Tipo:** Índice de Documentação Técnica

---

## Achados Transversais
1. **Estrutura de Documentação:** Ambos os arquivos são índices de documentação técnica, não contêm dados brutos ou código.
2. **Redação de Segredos:** O arquivo [2] contém tokens redigidos (`[REDACTED_LONG_TOKEN]`), indicando que dados sensíveis foram omitidos.
3. **Foco Técnico:** Ambos os arquivos referenciam problemas técnicos específicos (Fase 0: coleta de dados, Fase 7: Zimerman Bonding) e investigações forenses.

## Contradições/Gaps
1. **Ausência de Dados Brutos:** Nenhum dos arquivos contém dados brutos ou código; apenas referências a arquivos
