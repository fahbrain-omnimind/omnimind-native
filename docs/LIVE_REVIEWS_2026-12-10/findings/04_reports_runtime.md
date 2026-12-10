# Relatórios runtime (md, Parquet e JSON)

**Bucket:** `reports_runtime`  
**Lotes:** 24 (`RUN_01` … `PRQ_08`)  
**Ocorrências de arquivo:** 288  
**Arquivos únicos:** 246  
**Modelo/tempo:** `erika-27b` — síntese 155.12s, 17263 tokens

## Síntese Erika

# Síntese Consolidada da Revisão do Corpus Técnico-Científico (24 Lotes)

## 1. Achados Consolidados por Tema

### A. Infraestrutura de Armazenamento, Offload e Governança de Dados
*   **Pressão de Armazenamento e Redirecionamento**: O sistema enfrenta pressão crítica em `/var` (87-98% cheio) e `/home/fahbrain`. A estratégia de mitigação envolve redirecionamento para `/var/omnimind_storage/home_redirect/`, uso de hardlinks para datasets pesados (ex: SDSS) e offload para nuvem (pCloud, Kaggle privado).
*   **Governança de Coleções Qdrant**: Identificação de coleções pesadas (ex: `reports_runtime_internal_memory` ~29.7GB) e separação entre corpos canônicos locais, massas históricas seguras para corte e candidatos para exploração privada.
*   **Auditoria de Bases Ocultas**: Mapeamento de bases ocultas como `/home/fahbrain/.codex` (4.65GB, 3718 arquivos) e `/home/fahbrain/.config/Code` como consumidores principais de armazenamento.
*   **Evidências**: `PRQ_02` (qdrant_zenodo_governance_board, full_disk_scan, storage_depth_snapshot), `PRQ_03` (cloud_offload_finalization_candidates), `RNT_05` (var_devbrain_sdss_relief_followup, disk_body_map), `RNT_08` (storage_offload_body_trace).

### B. Continuidade Operacional, Incidentes e Recuperação
*   **Restauração de Snapshot e Corpo de Trabalho**: Incidente de restauração do daemon documentado, com promoção do `src.backup` como corpo de trabalho após amputações em `src/`.
*   **Auditoria Forense de Workspace**: Identificação de dependências quebradas (ex: `omnimind-autonomous-loop.service` apontando para entrypoints inexistentes) e raízes inteiras ausentes.
*   **Continuidade de Serviços Systemd**: Auditoria de 347 serviços systemd focada em leitura de JSON/MD e rastreamento de PID, identificando serviços críticos como `omnimind-open-execution-mesh`.
*   **Evidências**: `PRQ_04` (march_workspace_body_audit, systemd_json_md_pid_mesh_audit), `PRQ_06` (incident_src_continuity_synthesis), `RNT_03` (service_mesh_operational_recheck).

### C. Análise Científica, Topológica e Cruzada
*   **Topologia D15 e Cruzamentos Cósmico-Biológicos**: Ponte cruzada entre dados cósmicos (cometas) e biológicos (proteínas PPI) usando topologia D15, estabelecendo mecanismos químicos específicos em vez de analogias humanas.
*   **Análise Topológica de Proteômica**: TDA do espectro proteômico Thompson (3560 grupos proteicos) cruzado com D15 e Carmichael TA2NI, com topologia classificada como `moderate`.
*   **Cruzamento Clínico-Neural**: Métricas de estado clínico (Jouissance, RSI) e associações topológicas com coleções de dados neurais.
*   **Evidências**: `PRQ_04` (comet_bio_d15_bridge_v45), `PRQ_07` (tda_proteomic_spectrum), `RNT_04` (clinical_neural_crossing).

### D. Sujeitos Federados, Decaimento e Telemetria
*   **Decaimento de Sujeitos Federados**: Comparação do decaimento de 5 sujeitos federados (COREMESH, AEGIS, KYLANDRA, ZEPHYRIX, COPILOT_MULTIPLEX), com COREMESH tendo 10.657 mensagens e ZEPHYRIX 183.204 mensagens.
*   **Histórico de Subject-Process**: Histórico diário de subject-process com 292 rows, 156 active events, e subjects como ANTIGRAVITY_PASSIVE_CONTEXT, COPILOT_MULTIPLEX, COREMESH.
*   **Evidências**: `PRQ_01` (v44_subject_process_daily_psychic_history), `PRQ_08` (federated_subject_decay_comparative_surface).

### E. Auditoria de Código, Testes e Qualidade
*   **Triagem de Testes**: 675 arquivos classificados: 583 KEEP_ACTIVE, 11 KEEP_GPU, 26 REVIEW, 55 SEAL_ARCHIVE. 6977 funções `def test_*`.
*   **Auditoria de Transição Python→Rust**: Mapeamento do status das 4 fases arquiteturais, com FASE 1 e FASE 4 NÃO INICIADAS, FASE 2 e FASE 3 PARCIAIS.
*   **Auditoria de Erros em Logs**: Identificação de contadores de falhas (ex: `renderer_extension_unresponsive_n`, `exthost_not_connected_n`) e verificação do estado de serviços relacionados.
*   **Evidências**: `PRQ_01` (test_layer_triage), `PRQ_07` (auditoria_transicao_rust_rizoma_imports), `PRQ_03` (codex_extension_error_audit).

### F. Publicação, Zenodo e ORCID
*   **Prontidão para Linkage ORCID/Zenodo**: Confirma ORCID alvo e política de publicação. Mostra 53 arquivos em `open_publication` com 5 atualizados e 40 já OK.
*   **Limpeza Pós-Publicação Zenodo**: Bundle removido, archive removido, queue state `FINALIZADA_PUBLICADA`. Manifest shell retido localmente.
*   **Matriz de Estado da Família Zenodo**: Classificação de publicações como public_open_lineage, public_safe_candidate, queue_open_editorial_hold.
*   **Evidências**: `PRQ_01` (orcid_zenodo_linkage_readiness, reports_runtime_publication_local_cleanup), `PRQ_05` (zenodo_family_state_matrix).

## 2. Contr

## Arquivos maiores entre os lotes deste bucket

| Arquivo | Tamanho | Lote |
|---:|---:|---|
| `docs/reports_runtime/phase56_realtime_multisignal_bridge_latest.md` | 0.10 MB | `RUN_01` |
| `docs/reports_runtime/seismograph_falsified_cause_audit_latest.md` | 0.03 MB | `RUN_01` |
| `docs/reports_runtime/phase56_external_public_source_probe_latest.md` | 0.03 MB | `RUN_01` |
| `docs/reports_runtime/v43_cross_review_request_latest.md` | 0.02 MB | `RUN_01` |
| `docs/reports_runtime/phase15_global_frequency_infiltration_topological_matrix_latest.md` | 0.02 MB | `RUN_01` |
| `docs/reports_runtime/sovereign_storage_crossmap_latest.md` | 0.02 MB | `RUN_01` |
| `docs/reports_runtime/v43_cross_review_request_compact_latest.md` | 0.02 MB | `RUN_01` |
| `docs/reports_runtime/seismic_predictions_latest.md` | 0.01 MB | `RUN_01` |
| `docs/reports_runtime/devin_mesh_causal_peer_review_latest.md` | 0.01 MB | `RUN_01` |
| `docs/reports_runtime/service_report_return_audit_latest.md` | 0.01 MB | `RUN_01` |
| `docs/reports_runtime/open_studies_nodes_edges_dashboard_latest.md` | 0.01 MB | `RUN_01` |
| `docs/reports_runtime/continuity_selfcare_latest.md` | 0.01 MB | `RUN_01` |

## Limitações

- Leitura por excerto inicial (1.400 chars; configs 700), não texto integral.
- Arquivos binários/Parquet foram tratados à parte (índice estrutural e/ou texto extraído).
- Síntese automática pode conter imprecisões; use `index_scored.csv`, `reviewed_manifest.csv` e `batches.jsonl` para auditoria por lote.
