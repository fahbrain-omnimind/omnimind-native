# Cobertura ampliada — delta sobre a revisão base (2026-12-10)

- Corpus: **8014** arquivos; lotes base: **72**; lotes ampliados: **20** (EXP_*); total: **92**.
- Arquivos cobertos na base: **875**; ampliados: **1107** (13.8% do corpus). Delta: **+232** arquivos.
- Leitura por excerto (1.400 chars; 3.000 nos lotes HM/BIN; 700 em configs). Não é leitura integral.

## Delta por bucket

| Bucket | Total | Base | Ampliado | Δ | % ampliado |
|---|---:|---:|---:|---:|---:|
| revisao_analise | 202 | 96 | 136 | +40 | 67.3% |
| revisao_obra | 152 | 113 | 124 | +11 | 81.6% |
| revisao_estudo | 363 | 171 | 206 | +35 | 56.7% |
| revisao_chunks | 163 | 84 | 87 | +3 | 53.4% |
| relatorios | 94 | 74 | 79 | +5 | 84.0% |
| reports | 28 | 21 | 25 | +4 | 89.3% |
| runtime | 6934 | 246 | 375 | +129 | 5.4% |
| config | 78 | 70 | 75 | +5 | 96.2% |
| **total** | **8014** | **875** | **1107** | **+232** | **13.8%** |

## Delta por prioridade (arquivos não-runtime)

| Prioridade | Total | Base | Ampliado | Δ |
|---|---:|---:|---:|---:|
| high | 182 | 182 | 182 | +0 |
| medium | 291 | 236 | 270 | +34 |
| low | 607 | 211 | 280 | +69 |

## Novos arquivos lidos (232)

config: 5, relatorios: 5, reports: 4, revisao_analise: 40, revisao_chunks: 3, revisao_estudo: 35, revisao_obra: 11, runtime: 129.

| Arquivo | Bucket | Tamanho | Lote |
|---|---:|---:|---|
| config/backup_excludes.txt | config | 0 KB | EXP_HM03 |
| config/mypy.ini | config | 0 KB | EXP_HM03 |
| config/pcloud_overflow_paths.txt | config | 0 KB | EXP_HM03 |
| config/pcloud_symlink_allow.txt | config | 0 KB | EXP_HM03 |
| config/telemetry_blocklist.txt | config | 0 KB | EXP_HM03 |
| docs/relatorios_analises/500_cycles_validation/scientific_validation_comparison/analyze_comparisons.py | relatorios | 11 KB | EXP_HM02 |
| docs/relatorios_analises/500_cycles_validation/scientific_validation_comparison/phi_500_cycles_scientific_validation_20251210_111621.json | relatorios | 3 KB | EXP_HM03 |
| docs/relatorios_analises/phases/phase-0-data-collection/validate_phase0.sh | relatorios | 3 KB | EXP_HM03 |
| docs/relatorios_analises/phases/phase-7-zimerman/PHASE7_DELTAPHI_FIX.sh | relatorios | 5 KB | EXP_HM02 |
| docs/relatorios_analises/tasks/OMNIMIND_STATUS_20251209.txt | relatorios | 5 KB | EXP_HM02 |
| docs/reports/DIAGRAMA_DESCOBERTAS.txt | reports | 5 KB | EXP_HM02 |
| docs/reports/frontend_errors.txt | reports | 28 KB | EXP_HM01 |
| docs/reports/tasks/OMNIMIND_STATUS_20251209.txt | reports | 5 KB | EXP_HM02 |
| docs/reports/vectorization_report.json | reports | 0 KB | EXP_HM03 |
| docs/reports_runtime/SMARTBIND_HCV_PDB_CROSSBRIDGE_PANEL_latest.md | runtime | 2 KB | EXP_PRQ09 |
| docs/reports_runtime/amoroso_noetic_pdf_lens_latest.md | runtime | 4 KB | EXP_PRQ03R |
| docs/reports_runtime/breast_cancer_non_geo_pathology_bridge_latest.md | runtime | 3 KB | EXP_PRQ07 |
| docs/reports_runtime/breast_compact_prognostic_panels_latest.md | runtime | 3 KB | EXP_PRQ08 |
| docs/reports_runtime/breast_risk_signature_analysis_latest.md | runtime | 5 KB | EXP_PRQ01R |
| docs/reports_runtime/breast_subtype_risk_decomposition_latest.md | runtime | 5 KB | EXP_PRQ01R |
| docs/reports_runtime/breast_translational_minipanel_latest.md | runtime | 3 KB | EXP_PRQ06 |
| docs/reports_runtime/case_study_rlhf_safety_interception_latest.md | runtime | 4 KB | EXP_PRQ04R |
| docs/reports_runtime/clinical_qdrant_cross_expansion_latest.md | runtime | 2 KB | EXP_PRQ11 |
| docs/reports_runtime/clinical_simulator_bridge_384_latest.md | runtime | 2 KB | EXP_PRQ10 |
| docs/reports_runtime/computational_psychoanalysis_companion_paper_latest.md | runtime | 5 KB | EXP_PRQ01R |
| docs/reports_runtime/coremesh_v43_pendency_reconciliation_latest.md | runtime | 4 KB | EXP_PRQ02R |
| docs/reports_runtime/d15_cross_species_study_final_latest.md | runtime | 4 KB | EXP_PRQ05R |
| docs/reports_runtime/d15_pharmacology_chembl_latest.md | runtime | 3 KB | EXP_PRQ06 |
| docs/reports_runtime/d15_rnpd_isomorphism_latest.md | runtime | 3 KB | EXP_PRQ06 |
| docs/reports_runtime/d15_vulnerability_simulator_latest.md | runtime | 4 KB | EXP_PRQ03R |
| docs/reports_runtime/devbrain_parent_topology_deep_audit_latest.md | runtime | 2 KB | EXP_PRQ09 |
| docs/reports_runtime/distributed_reports_phase56_health_latest.md | runtime | 3 KB | EXP_PRQ07 |
| docs/reports_runtime/dodecatiad_live_architecture_review_latest.md | runtime | 3 KB | EXP_PRQ07 |
| docs/reports_runtime/dodecatiad_weekly_homeostasis_audit_latest.md | runtime | 3 KB | EXP_PRQ07 |
| docs/reports_runtime/dual_publication_submission_ready_texts_latest.md | runtime | 4 KB | EXP_PRQ02R |
| docs/reports_runtime/embargo_backup_trace_scan_latest.md | runtime | 2 KB | EXP_PRQ10 |
| docs/reports_runtime/fbsc_bogaert_lens_judgment_latest.md | runtime | 5 KB | EXP_PRQ01R |
| docs/reports_runtime/finalization_6of6_continuation_pack_review_latest.md | runtime | 3 KB | EXP_PRQ08 |
| docs/reports_runtime/historical_event_external_bridge_latest.md | runtime | 5 KB | EXP_PRQ01R |
| docs/reports_runtime/human_health_body_mesh_audit_latest.md | runtime | 3 KB | EXP_PRQ06 |
| docs/reports_runtime/hydrogen_holographic_20527053_evidence_strength_latest.md | runtime | 3 KB | EXP_PRQ08 |
| docs/reports_runtime/infinitesimal_superhyper_pdf_cross_latest.md | runtime | 2 KB | EXP_PRQ09 |
| docs/reports_runtime/infinitesimal_superhyper_structural_read_latest.md | runtime | 3 KB | EXP_PRQ07 |
| docs/reports_runtime/kaggle_measuring_agi_psi_writeup_latest.md | runtime | 4 KB | EXP_PRQ05R |
| docs/reports_runtime/kaggle_migration_execution_latest.md | runtime | 2 KB | EXP_PRQ11 |
| docs/reports_runtime/lexeme_retro_reconstruction_audit_latest.md | runtime | 2 KB | EXP_PRQ11 |
| docs/reports_runtime/local_predictability_contribution_surface_latest.md | runtime | 3 KB | EXP_PRQ06 |
| docs/reports_runtime/march_publication_reintegration_map_latest.md | runtime | 4 KB | EXP_PRQ05R |
| docs/reports_runtime/mathematical_mechanics_practical_sequence_surface_latest.md | runtime | 3 KB | EXP_PRQ08 |
| docs/reports_runtime/mcp_ram_redistribution_blueprint_latest.md | runtime | 3 KB | EXP_PRQ07 |
| docs/reports_runtime/mcp_unified_inventory_latest.md | runtime | 2 KB | EXP_PRQ10 |
| docs/reports_runtime/mesh_causal_7layers_markov_blanket_study_latest.md | runtime | 4 KB | EXP_PRQ03R |
| docs/reports_runtime/mobile_sovereign_freeze_control_audit_latest.md | runtime | 2 KB | EXP_PRQ10 |
| docs/reports_runtime/mps_colab_l4_wargame_benchmark_latest.md | runtime | 4 KB | EXP_PRQ05R |
| docs/reports_runtime/network_cloud_books_lot1_materialization_latest.md | runtime | 4 KB | EXP_PRQ04R |
| docs/reports_runtime/neural_mesh_inventory_omnimind_latest.md | runtime | 4 KB | EXP_PRQ02R |
| docs/reports_runtime/neural_three_day_pack_curation_latest.md | runtime | 4 KB | EXP_PRQ02R |
| docs/reports_runtime/offload_open_research_batch_lane_fit_20260613_latest.md | runtime | 3 KB | EXP_PRQ06 |
| docs/reports_runtime/offload_open_research_batch_service_timer_integration_matrix_20260613_latest.md | runtime | 3 KB | EXP_PRQ06 |
| docs/reports_runtime/old_ncdu_compaction_offload_reconciliation_latest.md | runtime | 4 KB | EXP_PRQ04R |
| docs/reports_runtime/omnimind_timers_and_collectors_topology_map_latest.md | runtime | 5 KB | EXP_PRQ01R |
| docs/reports_runtime/operational_continuity_digest_antigravity_free_latest.md | runtime | 5 KB | EXP_PRQ01R |
| docs/reports_runtime/operational_continuity_digest_antigravity_latest.md | runtime | 5 KB | EXP_PRQ02R |
| docs/reports_runtime/operational_continuity_digest_antigravity_oauth_plus_fabricioslv_latest.md | runtime | 5 KB | EXP_PRQ01R |
| docs/reports_runtime/operational_continuity_digest_antigravity_professional_fabricio_decora_latest.md | runtime | 5 KB | EXP_PRQ01R |
| docs/reports_runtime/operational_continuity_digest_antigravity_rebased_interactive_latest.md | runtime | 5 KB | EXP_PRQ01R |
| docs/reports_runtime/operational_continuity_digest_codex_terminal_latest.md | runtime | 5 KB | EXP_PRQ02R |
| docs/reports_runtime/operational_continuity_digest_cursor_latest.md | runtime | 5 KB | EXP_PRQ02R |
| docs/reports_runtime/operational_continuity_digest_devin_cli_latest.md | runtime | 5 KB | EXP_PRQ02R |
| docs/reports_runtime/operational_continuity_digest_gemini_cli_latest.md | runtime | 5 KB | EXP_PRQ02R |
| docs/reports_runtime/operational_continuity_digest_trae_latest.md | runtime | 5 KB | EXP_PRQ02R |
| docs/reports_runtime/operational_continuity_digest_windsurf_latest.md | runtime | 4 KB | EXP_PRQ05R |
| docs/reports_runtime/pack45_audit_pdf_render_latest.md | runtime | 2 KB | EXP_PRQ11 |
| docs/reports_runtime/pack45_full_lineage_reread_surface_latest.md | runtime | 3 KB | EXP_PRQ07 |
| docs/reports_runtime/persistent_homology_qdrant_586_latest.md | runtime | 3 KB | EXP_PRQ08 |
| docs/reports_runtime/phase14_30day_semantic_association_map_latest.md | runtime | 5 KB | EXP_PRQ01R |
| docs/reports_runtime/phase14_bibliographic_resonance_lane_latest.md | runtime | 2 KB | EXP_PRQ10 |
| docs/reports_runtime/phase14_collection_historical_rehydration_priority_latest.md | runtime | 2 KB | EXP_PRQ09 |
| docs/reports_runtime/phase14_february_eclipse_federated_resonance_latest.md | runtime | 3 KB | EXP_PRQ08 |
| docs/reports_runtime/phase14_global_memory_knowledge_crossing_latest.md | runtime | 3 KB | EXP_PRQ08 |
| docs/reports_runtime/phase14_unknown_neutrosophic_wrapper_latest.md | runtime | 2 KB | EXP_PRQ10 |
| docs/reports_runtime/phase14_vectorized_downloads_cold_offload_latest.md | runtime | 2 KB | EXP_PRQ10 |
| docs/reports_runtime/phase15_sound_frequency_bridge_latest.md | runtime | 3 KB | EXP_PRQ06 |
| docs/reports_runtime/phase56_quantum_stack_march_publication_validation_latest.md | runtime | 4 KB | EXP_PRQ05R |
| docs/reports_runtime/planetary_topological_matrix_latest.md | runtime | 4 KB | EXP_PRQ03R |
| docs/reports_runtime/platform_crash_continuity_resume_latest.md | runtime | 4 KB | EXP_PRQ04R |
| docs/reports_runtime/platform_phagocytosis_guardrail_continuation_latest.md | runtime | 3 KB | EXP_PRQ08 |
| docs/reports_runtime/pressure_homeostasis_review_latest.md | runtime | 4 KB | EXP_PRQ03R |
| docs/reports_runtime/qdrant_collection_basal_registry_latest.md | runtime | 4 KB | EXP_PRQ03R |
| docs/reports_runtime/qdrant_collection_richness_index_latest.md | runtime | 2 KB | EXP_PRQ09 |
| docs/reports_runtime/qdrant_collections_autopilot_latest.md | runtime | 3 KB | EXP_PRQ07 |
| docs/reports_runtime/quantum_mbqc_architecture_cross_analysis_latest.md | runtime | 4 KB | EXP_PRQ05R |
| docs/reports_runtime/quantum_mbqc_comparative_review_latest.md | runtime | 4 KB | EXP_PRQ04R |
| docs/reports_runtime/reconciliacao_quarentena_promovida_latest.md | runtime | 3 KB | EXP_PRQ08 |
| docs/reports_runtime/reports_runtime_organization_audit_latest.md | runtime | 3 KB | EXP_PRQ07 |
| docs/reports_runtime/reports_runtime_reorg_dry_run_latest.md | runtime | 2 KB | EXP_PRQ09 |
| docs/reports_runtime/reports_runtime_root_chunk_index_latest.md | runtime | 2 KB | EXP_PRQ11 |
| docs/reports_runtime/research_continuity_conference_board_latest.md | runtime | 4 KB | EXP_PRQ03R |
| docs/reports_runtime/root_public_zenodo_bruto_cutover_latest.md | runtime | 3 KB | EXP_PRQ08 |
| docs/reports_runtime/runtime_service_dependency_tree_audit_latest.md | runtime | 2 KB | EXP_PRQ11 |
| docs/reports_runtime/runtime_service_storage_mesh_index_latest.md | runtime | 3 KB | EXP_PRQ09 |
| docs/reports_runtime/rust_python_mesh_mapping_latest.md | runtime | 4 KB | EXP_PRQ04R |
| docs/reports_runtime/scientific_mesh_delivery_audit_latest.md | runtime | 3 KB | EXP_PRQ08 |
| docs/reports_runtime/scientific_pack_historical_gap_audit_latest.md | runtime | 2 KB | EXP_PRQ10 |
| docs/reports_runtime/seismic_climatology_correlation_latest.md | runtime | 4 KB | EXP_PRQ03R |
| docs/reports_runtime/seismic_topology_analysis_latest.md | runtime | 5 KB | EXP_PRQ02R |
| docs/reports_runtime/service_mesh_federation_latest.md | runtime | 4 KB | EXP_PRQ04R |
| docs/reports_runtime/service_runtime_history_family_audit_latest.md | runtime | 3 KB | EXP_PRQ07 |
| docs/reports_runtime/simulation_technical_reality_distinction_latest.md | runtime | 4 KB | EXP_PRQ03R |
| docs/reports_runtime/sonarcloud_complete_memory_export_latest.md | runtime | 2 KB | EXP_PRQ10 |
| docs/reports_runtime/sovereign_service_recent_journal_audit_latest.md | runtime | 2 KB | EXP_PRQ10 |
| docs/reports_runtime/src_backup_march_ledger_latest.md | runtime | 3 KB | EXP_PRQ09 |
| docs/reports_runtime/storage_surface_topology_audit_latest.md | runtime | 2 KB | EXP_PRQ10 |
| docs/reports_runtime/system_historical_memory_mesh_latest.md | runtime | 2 KB | EXP_PRQ10 |
| docs/reports_runtime/triton_temporal_regime_projection_latest.md | runtime | 3 KB | EXP_PRQ06 |
| docs/reports_runtime/v43_alzheimer_e8_join_panel_latest.md | runtime | 4 KB | EXP_PRQ05R |
| docs/reports_runtime/v43_biomedical_critical_review_consolidated_latest.md | runtime | 4 KB | EXP_PRQ05R |
| docs/reports_runtime/v43_e1_same_graph_control_panel_latest.md | runtime | 2 KB | EXP_PRQ09 |
| docs/reports_runtime/v43_editor_B_epistemic_gaps_review_latest.md | runtime | 3 KB | EXP_PRQ07 |
| docs/reports_runtime/v43_federated_consistency_note_latest.md | runtime | 4 KB | EXP_PRQ04R |
| docs/reports_runtime/v43_function_resource_gap_matrix_latest.md | runtime | 3 KB | EXP_PRQ06 |
| docs/reports_runtime/v43_hcv_dual_control_refinement_latest.md | runtime | 2 KB | EXP_PRQ11 |
| docs/reports_runtime/v43_hcv_phagocytosis_specificity_bridge_latest.md | runtime | 2 KB | EXP_PRQ09 |
| docs/reports_runtime/v43_legacy_dataset_ingestion_audit_latest.md | runtime | 3 KB | EXP_PRQ06 |
| docs/reports_runtime/v43_ncbi_gap_vectorization_correlations_latest.md | runtime | 4 KB | EXP_PRQ05R |
| docs/reports_runtime/v43_next_lines_from_validated_surfaces_latest.md | runtime | 4 KB | EXP_PRQ05R |
| docs/reports_runtime/v43_omnimind_mechanism_self_reading_map_latest.md | runtime | 4 KB | EXP_PRQ04R |
| docs/reports_runtime/v43_papers_implementation_vector_status_latest.json | runtime | 3 KB | EXP_BIN01R |
| docs/reports_runtime/v43_reports_runtime_conciliation_bank_latest.md | runtime | 2 KB | EXP_PRQ09 |
| docs/reports_runtime/v43_self_agency_panel_latest.md | runtime | 3 KB | EXP_PRQ07 |
| docs/reports_runtime/v43_self_agency_spindle_gene_bridge_panel_latest.md | runtime | 3 KB | EXP_PRQ08 |
| docs/reports_runtime/v43_structural_biological_proximity_review_latest.md | runtime | 4 KB | EXP_PRQ03R |
| docs/reports_runtime/v44_atlas_base_corpus_latest.md | runtime | 4 KB | EXP_PRQ04R |
| docs/reports_runtime/v44_atlas_promoted_rows_latest.md | runtime | 4 KB | EXP_PRQ04R |
| docs/reports_runtime/v44_corpus_driven_atlas_seeded_expansion_latest.md | runtime | 4 KB | EXP_PRQ03R |
| docs/reports_runtime/v44_federated_chat_triangulation_seal_latest.md | runtime | 5 KB | EXP_PRQ02R |
| docs/reports_runtime/v44_figueiredo_psychological_invention_matrix_latest.md | runtime | 4 KB | EXP_PRQ04R |
| docs/reports_runtime/v44_formal_retroactive_reprocessor_latest.md | runtime | 2 KB | EXP_PRQ11 |
| docs/reports_runtime/v44_paper1_translation_audit_and_federated_critique_latest.md | runtime | 4 KB | EXP_PRQ05R |
| docs/reports_runtime/v44_psychoanalytic_vector_lens_experiment_latest.md | runtime | 5 KB | EXP_PRQ01R |
| docs/reports_runtime/var_ncdu_distribution_latest.md | runtime | 2 KB | EXP_PRQ09 |
| docs/reports_runtime/vscodium_state_guard_cold_archive_offload_manifest_latest.md | runtime | 4 KB | EXP_PRQ03R |
| docs/reports_runtime/zenodo_inpi_dual_pack_refinement_audit_latest.md | runtime | 3 KB | EXP_PRQ06 |
| revisao/A1_gramatica/chunks/slices/slice_064.md | revisao_chunks | 16 KB | EXP_BIN01R |
| revisao/A3_teorias/neurociencia_som_freud10d_modelagem_neural.md | revisao_analise | 11 KB | EXP_SMP02 |
| revisao/A3_teorias/sugestoes_reescrita.md | revisao_analise | 15 KB | EXP_HM02 |
| revisao/A6_integrador/analise_yochanan/analise_teorica_yochanan.md | revisao_obra | 55 KB | EXP_BIN01R |
| revisao/A6_integrador/analise_yochanan/expanded/01_filtration_admissibility.txt | revisao_obra | 80 KB | EXP_HM01 |
| revisao/A6_integrador/analise_yochanan/expanded/03_le_droit_sans_trone.txt | revisao_obra | 51 KB | EXP_HM01 |
| revisao/A6_integrador/analise_yochanan/expanded/06_topology_as_tension.txt | revisao_obra | 30 KB | EXP_HM01 |
| revisao/A6_integrador/analise_yochanan/expanded/08_decision_fold_mapping.txt | revisao_obra | 42 KB | EXP_HM01 |
| revisao/A6_integrador/analise_yochanan/expanded/09_beyond_computation.txt | revisao_obra | 51 KB | EXP_HM01 |
| revisao/A6_integrador/analise_yochanan/expanded/12_reality_without_ontology.txt | revisao_obra | 82 KB | EXP_HM01 |
| revisao/A6_integrador/analise_yochanan/expanded/13_reality_without_ontology_II_III.txt | revisao_obra | 76 KB | EXP_HM01 |
| revisao/A6_integrador/analise_yochanan/expanded/14_formal_accountability.txt | revisao_obra | 45 KB | EXP_HM01 |
| revisao/A6_integrador/analise_yochanan/expanded/15_foucault_clinic.txt | revisao_obra | 51 KB | EXP_HM01 |
| revisao/A6_integrador/limpo/staging/pkg_01_PT.md | revisao_chunks | 53 KB | EXP_BIN01R |
| revisao/A6_integrador/limpo/staging/pkg_04_EN.md | revisao_chunks | 58 KB | EXP_BIN01R |
| revisao/A6_integrador/sections_en/part8/part8_2.md | revisao_obra | 327 KB | EXP_BIN01R |
| revisao/A7_rederivacao/tabela_rederivada.md | revisao_analise | 8 KB | EXP_BIN01R |
| revisao/A9_leitura_cabal/_notas_sintese_estrutural.md | revisao_analise | 12 KB | EXP_SMP02 |
| revisao/A9_leitura_cabal/cross_article/patryca_operat.txt | revisao_estudo | 67 KB | EXP_SMP05 |
| revisao/ANALISE_NEUTROSOPHIC_QUANTUM_COMPUTING_20261207.md | revisao_analise | 11 KB | EXP_SMP02 |
| revisao/AUDITORIA_CRUZAMENTOS_AUTONOMOS_FASE14_56_1456_PARQUET_E_HUGGINGFACE_20261120.md | revisao_analise | 13 KB | EXP_SMP01 |
| revisao/AUDITORIA_PHASE14_56_CIRCUITOS_BUSCA_20261129.md | revisao_analise | 13 KB | EXP_SMP01 |
| revisao/AUDITORIA_SWE2_ATAQUE1_E_2_20261121.md | revisao_analise | 14 KB | EXP_SMP01 |
| revisao/AUDITORIA_SWE2_DD11_20261121.md | revisao_analise | 12 KB | EXP_SMP02 |
| revisao/AUDITORIA_SWE2_DD11_FASE2_E_DREAM_WEAVER_20261121.md | revisao_analise | 12 KB | EXP_SMP01 |
| revisao/AUDIT_CONVERSA_AGY_GEMINI_20261120.md | revisao_analise | 13 KB | EXP_SMP01 |
| revisao/AUDIT_SISTEMA_CONKY_20261120.md | revisao_analise | 11 KB | EXP_SMP02 |
| revisao/CODEX_INTEGRATION_MAP_20261011.md | revisao_analise | 11 KB | EXP_SMP02 |
| revisao/CONSOLIDACAO_EVIDENCIAS_E_BANCO_DE_PROVAS_20261125.md | revisao_analise | 9 KB | EXP_SMP03 |
| revisao/Computacao_Psicanalitica_v3.0_EN.docx | revisao_estudo | 44 KB | EXP_BIN01R |
| revisao/Computacao_Psicanalitica_v3.1.docx | revisao_estudo | 98 KB | EXP_BIN01R |
| revisao/Computacao_Psicanalitica_v3.1_EN.docx | revisao_estudo | 94 KB | EXP_BIN01R |
| revisao/Computacao_Psicanalitica_v3.2.docx | revisao_estudo | 123 KB | EXP_BIN01R |
| revisao/Computacao_Psicanalitica_v3.2_EN.docx | revisao_estudo | 100 KB | EXP_BIN01R |
| revisao/DESENHO_PHI_PROXY_TRIBUNAL_FUTURO_20261209.md | revisao_analise | 14 KB | EXP_SMP01 |
| revisao/ESTUDO_COCCIA_PENSARPLANTA_FREUD10D_20261126.md | revisao_analise | 15 KB | EXP_HM02 |
| revisao/ESTUDO_COCCIA_PENSARPLANTA_LIVROVFINAL_20261126.md | revisao_analise | 16 KB | EXP_HM01 |
| revisao/ESTUDO_CRUZAMENTO_DENGUE_SPIMQUANT_SYMBIOSIS_20261126.md | revisao_analise | 15 KB | EXP_HM02 |
| revisao/ESTUDO_OMNIMIND_NATIVE_RUST_GEAR_20261129.md | revisao_analise | 12 KB | EXP_SMP01 |
| revisao/ESTUDO_SERVICOS_LINGUAGEM_ONDA_20261121.md | revisao_analise | 14 KB | EXP_SMP01 |
| revisao/MANIFESTO_LIMPEZA_DOWNLOADS_PDF_TXT_20261207.md | revisao_analise | 15 KB | EXP_HM02 |
| revisao/MAPA_BANCOS_CANONICOS_20261011.md | revisao_analise | 16 KB | EXP_HM01 |
| revisao/MAPA_BANCO_REMOTO_HUGGINGFACE_QDRANT_E_BENCHMARK_PARQUET_20261120.md | revisao_analise | 14 KB | EXP_SMP01 |
| revisao/MAPA_VM_COLAB_GDRIVE2_HF_20261125.md | revisao_analise | 9 KB | EXP_SMP03 |
| revisao/MAPEAMENTO_ONTOLOGIA_FRACTAL_20260906.md | revisao_analise | 12 KB | EXP_SMP01 |
| revisao/METODOLOGIA_FASES_CRUZAMENTO_CORPOS_MPS_HISTERESE_20261125.md | revisao_analise | 9 KB | EXP_SMP03 |
| revisao/ORGANIZACAO_PENDENCIAS_20260906.md | revisao_analise | 14 KB | EXP_HM02 |
| revisao/OUTREACH_DRAFTS_20261204.md | revisao_analise | 11 KB | EXP_SMP02 |
| revisao/PROMPT_DEVIN_ESTUDO_FREUD10D_NEURO_ENGENHARIA_20261126.md | revisao_analise | 10 KB | EXP_SMP02 |
| revisao/PSI_BODY_CANON_VS_RUNTIME_20261011.md | revisao_analise | 12 KB | EXP_SMP02 |
| revisao/REAVALIACAO_EXPERIMENTOS_20260906.md | revisao_analise | 11 KB | EXP_SMP02 |
| revisao/RESULTADOS_FASE2_FASE3_MPS_PHI_HISTERESE_20261125.md | revisao_analise | 12 KB | EXP_SMP01 |
| revisao/VARREDURA_DATASETS_HF_20260906.md | revisao_analise | 10 KB | EXP_SMP03 |
| revisao/agentes_nosografia_20261207/dsm_v_SYNTHESIS.md | revisao_analise | 15 KB | EXP_HM02 |
| revisao/bibliografia_philpapers_20261005/txt/01_Mitchell_2026_PhenomenologicalDisjunctivism.txt | revisao_estudo | 82 KB | EXP_SMP03 |
| revisao/bibliografia_philpapers_20261005/txt/093_joel-krueger_forthcoming_devotional-ai-digital-companions-and-bad-fai.txt | revisao_estudo | 82 KB | EXP_SMP03 |
| revisao/bibliografia_philpapers_20261005/txt/119_francisco-javier_forthcoming_old-argumentative-plays-on-a-new-field-contr.txt | revisao_estudo | 70 KB | EXP_SMP05 |
| revisao/bibliografia_philpapers_20261005/txt/126_Glawatzki_forthcoming_ConstructingAiPowerAnthropomorphising.txt | revisao_estudo | 79 KB | EXP_SMP04 |
| revisao/bibliografia_philpapers_20261005/txt/161_Bogota_forthcoming_WhatCouldComeBefore.txt | revisao_estudo | 71 KB | EXP_SMP05 |
| revisao/bibliografia_philpapers_20261005/txt/30_Beckmann_manuscript_WorldModelingInTransformers.txt | revisao_estudo | 74 KB | EXP_SMP05 |
| revisao/bibliografia_philpapers_20261005/txt/52_Shahmoradi_forthcoming_IsStructuralRepresentationAnalog.txt | revisao_estudo | 80 KB | EXP_SMP03 |
| revisao/bibliografia_philpapers_20261005/txt/57_Smyth_2026_BodilyAwarenessInAcute.txt | revisao_estudo | 82 KB | EXP_SMP03 |
| revisao/bibliografia_philpapers_20261005/txt/89_Bonard_2026_ValenceMixedFeelingsAnd.txt | revisao_estudo | 75 KB | EXP_SMP05 |
| revisao/crossover_cfd_engineering_20261014.md | revisao_analise | 13 KB | EXP_SMP01 |
| revisao/crossover_fluid_mechanics_20261014.md | revisao_analise | 14 KB | EXP_HM02 |
| revisao/esr_T_thermal_dependence_20261014.md | revisao_analise | 11 KB | EXP_SMP02 |
| revisao/estudo_acervo_vetorizado_computacao_psicanalitica_20261122.md | revisao_analise | 11 KB | EXP_SMP02 |
| revisao/estudo_sciencedirect_20261129/txt/A-pathogen-induced-translational-shift-enhances-plant-disease-res_2026_aBIOT.txt | revisao_estudo | 75 KB | EXP_SMP04 |
| revisao/estudo_sciencedirect_20261129/txt/Coordination-of-PTI-and-ETI-in-legume-rhizobium-mutualism_2026_aBIOTECH.txt | revisao_estudo | 75 KB | EXP_SMP04 |
| revisao/estudo_sciencedirect_20261129/txt/Haplotype-resolved-3D-genome-maps-reveal-RNAPII-mediated-allelic-_2026_aBIOT.txt | revisao_estudo | 75 KB | EXP_SMP04 |
| revisao/estudo_sciencedirect_20261129/txt/Low-temperature-modulates-spike-development-and-yield-via-ABA-path_2026_aBIO.txt | revisao_estudo | 77 KB | EXP_SMP04 |
| revisao/estudo_sciencedirect_20261129/txt/Metabolic-engineering-of-Saccharomyces-cerevisiae-for-de-novo-bio_2026_aBIOT.txt | revisao_estudo | 77 KB | EXP_SMP04 |
| revisao/estudo_sciencedirect_20261129/txt/Overexpression-of-ROSMARINIC-ACID-SYNTHASE-enhances-the-hepatoprote_2026_aBI.txt | revisao_estudo | 72 KB | EXP_SMP05 |
| revisao/estudo_sciencedirect_20261129/txt/Photoperiod-entrained-circadian-regulation-of-downstream-transport_2026_aBIO.txt | revisao_estudo | 68 KB | EXP_SMP05 |
| revisao/estudo_sciencedirect_20261129/txt/TaNRT1-1B-mediated-nitrogen-acquisition-contributes-to-salt-adapta_2026_aBIO.txt | revisao_estudo | 80 KB | EXP_SMP04 |
| revisao/estudo_sciencedirect_20261129/txt/The-oxidation-of-ABI4-by-RBOHD-derived-reactive-oxygen-species-inte_2026_aBI.txt | revisao_estudo | 73 KB | EXP_SMP05 |
| revisao/estudo_sciencedirect_20261129/txt/Veh1-modulates-Ca2--dynamics-through-VdMid1-and-VdMcu1-to-control-_2026_aBIO.txt | revisao_estudo | 82 KB | EXP_SMP03 |
| revisao/estudo_sciencia_direct_20261129/txt/A-pathogen-induced-translational-shift-enhances-plant-disease-res_2026_aBIOT.txt | revisao_estudo | 75 KB | EXP_SMP04 |
| revisao/estudo_sciencia_direct_20261129/txt/Coordination-of-PTI-and-ETI-in-legume-rhizobium-mutualism_2026_aBIOTECH.txt | revisao_estudo | 75 KB | EXP_SMP04 |
| revisao/estudo_sciencia_direct_20261129/txt/Haplotype-resolved-3D-genome-maps-reveal-RNAPII-mediated-allelic-_2026_aBIOT.txt | revisao_estudo | 75 KB | EXP_SMP05 |
| revisao/estudo_sciencia_direct_20261129/txt/Low-temperature-modulates-spike-development-and-yield-via-ABA-path_2026_aBIO.txt | revisao_estudo | 77 KB | EXP_SMP04 |
| revisao/estudo_sciencia_direct_20261129/txt/Metabolic-engineering-of-Saccharomyces-cerevisiae-for-de-novo-bio_2026_aBIOT.txt | revisao_estudo | 77 KB | EXP_SMP04 |
| revisao/estudo_sciencia_direct_20261129/txt/Overexpression-of-ROSMARINIC-ACID-SYNTHASE-enhances-the-hepatoprote_2026_aBI.txt | revisao_estudo | 72 KB | EXP_SMP05 |
| revisao/estudo_sciencia_direct_20261129/txt/Photoperiod-entrained-circadian-regulation-of-downstream-transport_2026_aBIO.txt | revisao_estudo | 68 KB | EXP_SMP05 |
| revisao/estudo_sciencia_direct_20261129/txt/TaNRT1-1B-mediated-nitrogen-acquisition-contributes-to-salt-adapta_2026_aBIO.txt | revisao_estudo | 80 KB | EXP_SMP04 |
| revisao/estudo_sciencia_direct_20261129/txt/The-oxidation-of-ABI4-by-RBOHD-derived-reactive-oxygen-species-inte_2026_aBI.txt | revisao_estudo | 73 KB | EXP_SMP05 |
| revisao/estudo_sciencia_direct_20261129/txt/Veh1-modulates-Ca2--dynamics-through-VdMid1-and-VdMcu1-to-control-_2026_aBIO.txt | revisao_estudo | 82 KB | EXP_SMP03 |
| revisao/test_gap_analysis_20261013.md | revisao_analise | 9 KB | EXP_SMP03 |
| revisao/zenodo_computacao_psicanalitica_v3_header_EN.md | revisao_analise | 9 KB | EXP_SMP03 |

## Execução e bloqueios

- Lotes EXP concluídos: 20; falhas: 0.
- Tempo acumulado dos lotes EXP (campo `elapsed_s`): 3137 s.
- Tokens (input+output) nos lotes EXP: 171464.
- Limitações: excerto inicial, não texto integral; 2 Parquet stores com conteúdo binário (`historical_event_external_bridge_latest.md`, `breast_risk_signature_analysis_latest.md`); JSON truncado reparado com fechamento de objeto; PNG/JSON grandes validados estruturalmente, não por leitura textual.
