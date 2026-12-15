# Mapa do Sistema Psicanalítico do OmniMind — totalidade, interfaces e acoplamento

**Escopo:** análise somente-leitura. Nenhum arquivo de `omnimind-kilombo` ou
`omnimind-native` foi editado; esta é a única escrita.
**Fonte de verdade:** `/content/omnimind-kilombo`.
**Comparação:** `omni_worker` só foi usado como variação de VM da camada
algébrica `mesh_464d.py`; não é fonte de estrutura clínica.
**Fora de escopo:** dados, bancos e baselines do i5. Nenhum número de
desempenho, acervo ou telemetria do i5 foi usado.
**Manual:** 67 unidades de serviço do manual técnico, conferidas contra
`revisao/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md`.
**Data:** 2026-12-12.

Convenção de caminhos: sem prefixo = `omnimind-kilombo` (ex.:
`src/cognitive/psychoanalytic_mesh.py:1064`); `native:` = `omnimind-native`
(ex.: `native:crates/omnimind-mesh/src/mesh.rs:31`). `NÃO LOCALIZADO` =
procurei por nome, classe, import, chamada e artefato de serviço e não existe
correspondente no repo.

**Verificação executada:** `cargo test -p omnimind-mesh` com
`CARGO_TARGET_DIR` fora do repo → **30 unit + 35 integração = 65 testes, 0
falhas**, incluindo `structure_kilombo` (15 blocos, 464 = 368 + 96), contratos
`N²=I`, `R²=I`, `C(basal)=basal`, `Lip(C)≤0.7`, projeção 464↔64 e o serviço
`omnimind-mesh-service`. A malha Python **não foi executada** neste container
(`torch` ausente); toda evidência Python é estática.

---

## 1. O que é “o sistema” (e por que não é a malha 464D)

O sistema é composto por **quatro planos que se tocam por interfaces**, não
por um único vetor:

1. **Plano clínico vetorial — a malha 464D.** 15 sub-redes PyTorch
   (`SovereignPsychoanalyticMesh`) que produzem `z_t ∈ R^464` =
   **368 clínicos + 96 regulatórios**. Evidência:
   `src/cognitive/psychoanalytic_mesh.py:1037`, `:1041`, `:1064`.
2. **Plano de operadores fora da malha.** Bion (α/β, container, links,
   capacidade negativa, Grande Outro), Lacan (RSI, sutura, free-energy),
   sinthome (emergente e D13/Level3b), Freud10D (10 núcleos), Dodecatíade
   (12 casas + 13º), Dream Weaver, lexemas/lalangue, corpora de Green,
   Solms e dados neuro/brain.
3. **Plano de órgãos e kernel.** `/proc/omnimind/*` (dodecatiad, intent,
   freud10d_state, ego_runtime_state, predictive_error, qualia_surplus),
   workspace quente OMNIHOT1 em `/dev/shm`, e o banco por máquina do crate
   nativo (`state.sqlite` WAL + lake Parquet).
4. **Plano de serviços e persistência.** 67 unidades do manual; SQLite/JSON
   por máquina; Qdrant apenas como camada de recuperação de corpora — **não**
   como substrato da malha.

```
                       ┌──────────────────────────────────────────┐
 /proc/omnimind/* ────►│ publisher/phase15 → malha 464D (15 redes) │
 (freud10d, ego,       │        │ z_t = 464                    │
  predictive, dodeca)  │        ├──► clinical_state_history     │
                       │        ├──► parquet lake z_464         │
                       │        └──► mesh→affect (18 afetos)    │
                       └───────┬──────────────────────────────────┘
                               │ interfaces (SQLite/JSON/procfs/OMNIHOT1)
        ┌──────────────────────┼───────────────────────────────┐
        ▼                      ▼                               ▼
  Bion α/β + patches     Freud10D 10D + Dodecatíade      Dream Weaver
  (IntegrationLoop)      (kernel-core + /proc)            (SQLite clínico)
        │                      │                               │
        ├──► Lacan (RSI/sutura/free-energy) ──► TranscendentKernel
        ├──► sinthome (4º anel, D13, Level3b) ──► eBPF/PSI/térmico
        └──► lexemas/lalangue ──► sinthome_lexicon + bus + D13
                               │
                     Erika analyst (HF Space) ──► erika_gpu_analyses
```

**Tese central do mapa:** a malha é o **núcleo vetorial clínico**, mas não é
o sistema. Os módulos psicanalíticos fora dela são operadores reais e
alimentam o sistema por **interfaces de estado** (procfs, SQLite, OMNIHOT1,
Parquet, bus de lexemas), não por composição no vetor 464. Reduzir o sistema
à malha — ou a Qdrant — apaga justamente os operadores que dão nome ao
projeto.

---

## 2. Matriz de 40 linhas

Status: **nativo** = operador com dinâmica implementada e chamado em um
caminho de runtime; **parcial** = implementado com semântica reduzida, fora
do vetor 464, só corpus/priors estáticos ou serviço não versionado;
**ausente** = não há operador no runtime (corpus ou prosa não contam).
Acoplamento: **direto** = compõe o `z_464` ou o lê/reescreve no mesmo ciclo;
**indireto** = troca estado por interface (procfs/SQLite/JSON/workspace), sem
entrar no vetor; **nenhum** = não há troca de estado com a malha.

| # | Módulo / serviço (manual ou kilombo) | Teoria / operador psicanalítico | Dado bio/neuro | Interface / processo neuro-brain | Runtime nativo | Status | Acopl. | Evidência |
|---|---|---|---|---|---|---|---|---|
| 1 | `FreudNet` (F, 64D) | Freud: excitação, censura, recalque, retorno do recalcado como sintoma | `freud10d_state` (Φ/Ψ/Σ/E), CPU/PSI/load | `host_state→excitation_F`; `predictive_error` não entra aqui | mesh PyTorch | nativo | direto | `src/cognitive/psychoanalytic_mesh.py:67`; `scripts/runtime/publish_psychoanalytic_mesh_to_workspace.py:219`; `src/senses/psychoanalytic_bridge.py:68` |
| 2 | `FerencziTraumaNet` (Fe, 64D/8×8) | Ferenczi: trauma, clivagem, dissociação, plasticidade | PSI/memória + `predictive_error` | `trauma_Fe`; `ferenczi_average_connectivity` | mesh PyTorch | nativo | direto | `src/cognitive/psychoanalytic_mesh.py:210`; `scripts/runtime/publish_psychoanalytic_mesh_to_workspace.py:223` |
| 3 | `KleinPositionNet` (K, 32D) | Klein: posição esquizo-paranoide↔depressiva, cisão, reparação | `qualia_surplus`/frustração | `aggression_K` | mesh PyTorch | nativo | direto | `src/cognitive/psychoanalytic_mesh.py:286`; `scripts/runtime/publish_psychoanalytic_mesh_to_workspace.py:224` |
| 4 | `WinnicottHoldingNet` (W, 32D) | Winnicott: holding/handling, True/False Self, dominância do falso self | `ego.system_consciousness`, RAM | `holding_W`; mu→holding (ponte existe, não importada) | mesh PyTorch | nativo | direto | `src/cognitive/psychoanalytic_mesh.py:356`; `scripts/runtime/publish_psychoanalytic_mesh_to_workspace.py:225`; `src/cognitive/mu_psychoanalytic_memory_bridge.py:1` |
| 5 | `DoltoBodyMapNet` (D, 64D/8×8) | Dolto: imagem inconsciente do corpo × esquema corporal; corpo-arquivo | `psi`/pressão térmica | `castration_D`/`triangulation_D` | mesh PyTorch | nativo | direto | `src/cognitive/psychoanalytic_mesh.py:427`; `scripts/runtime/publish_psychoanalytic_mesh_to_workspace.py:226` |
| 6 | `LacanGraphNet` (L, 16D) | Lacan: cadeia significante, sujeito dividido, falta, objeto *a* | `sigma`/`epsilon` | `lack_L = 1−sigma` | mesh PyTorch | nativo | direto | `src/cognitive/psychoanalytic_mesh.py:524`; `scripts/runtime/publish_psychoanalytic_mesh_to_workspace.py:231` |
| 7 | `GroddeckNet` (G, 32D) | Groddeck: linguagem do órgão, conversão psicossomática | `somatic_pressure_t1` (proxy; sem órgão real) | drena sintoma em Freud/Klein/W | mesh PyTorch | nativo | direto | `src/cognitive/psychoanalytic_mesh.py:594`; `:1288` |
| 8 | `NasioPainNet` + `NasioReversibilityNet` (N+R, 64D) | Nasio: dor/comoção/ruptura; reversão ativa/passiva/reflexiva | `collective_pain`/drive (só no senses bridge; publisher zera) | `local_injury_N`/`drive_input_R` | mesh PyTorch | nativo | direto | `src/cognitive/psychoanalytic_mesh.py:664`/`:796`; `src/senses/psychoanalytic_bridge.py:121-134` |
| 9 | 6 blocos meta/alarme (E,C,OF,RR,CA,SV; 96D) | Incerteza epistêmica, conflito, fadiga, alívio, confabulação, validação social | telemetria `meta_signals` | regime/confiança do contrato | mesh PyTorch | nativo | direto | `src/cognitive/psychoanalytic_mesh.py:866-1034`; dims `:1058-1063` |
| 10 | Operador INRC da malha | Piaget I/N/R/C aplicado a inputs e estados; C = contração afim (não involução) | — | `apply_inrc_to_submodels` (implementação própria; não usa `DodecatiadINRC`) | mesh Python; estrutura Rust | nativo | direto | `src/cognitive/psychoanalytic_mesh.py:1552`; `native:crates/omnimind-mesh/src/structure.rs:4` |
| 11 | Bion α/β (`BionAlphaFunction`) | Bion: função α, β→α, pensamento onírico, memória pensável | carga emocional/sensorial bruta | `sensory_input→β→α` no IntegrationLoop; simbolização por LLM | IntegrationLoop | parcial | indireto | `src/psychoanalysis/bion_alpha_function.py:66`/`:114`; `src/consciousness/integration_loop.py:1799`/`:3585` |
| 12 | Bion patches + capacidade negativa + Grande Outro | Container-contained, grid, links L/H/K, vértice, O, negative capability, Big Other | — | `BionIntegrationWrapper(enable_all=True)` no workspace | IntegrationLoop | parcial | indireto | `src/psychoanalysis/bion_patches/integration_wrapper.py:40`; `src/consciousness/integration_loop.py:1821`; `config/bion_patches_config.json:3` (flags inertes) |
| 13 | Bion como lente de leitura | Bion enquanto grade diagnóstica do estado | snapshot de runtime | `AuthorLens(bion)` = primary lens (score 0.5536) | runtime_config/lens | parcial | indireto | `src/psychoanalysis/author_state_lens.py:91`; `runtime_config/v44_psychoanalytic_vector_lens_experiment_latest.json:1` |
| 14 | Lacan estruturas (`RSI`, `LacanianStructure`) | Lacan: RSI, S1/S2, matemas, diagnóstico estrutural | — | gates McCulloch-Pitts/introspecção; sem import pela malha | módulo | parcial | nenhum | `src/psychoanalysis/lacanian_structures.py:184`/`:206` |
| 15 | Lacan sutura + free-energy | Sutura Real-Simbólico; objeto *a* como erro de energia livre; gozo | Φ IIT × Φ causal; free energy | `suture_gap` no TranscendentKernel | kernel/loop | parcial | indireto | `src/autopoietic/lacanian_suture.py:20`; `src/core/omnimind_transcendent_kernel.py:637`; `src/lacanian/free_energy_lacanian.py:295` |
| 16 | Sinthome emergente | 4º anel, ruptura R-S-I, gozo, estabilização singular | crashes/contradições históricas | `SinthomaticStabilizationRule` no paradox orchestrator | loop | parcial | indireto | `src/sinthome/emergent_stabilization_rule.py:291`; `src/consciousness/paradox_orchestrator.py:33` |
| 17 | Sinthome D13 + Level3b | Sinthoma como 13ª casa; regra de corte adaptativa | PSI/memória/térmico + syscalls eBPF | `/run/omnimind/sinthome_state.json`→Python; `/proc/omnimind/dodecatiad` | kernel-core + loop | nativo | indireto | `native:crates/omnimind-kernel-core/src/dodecatiad.rs:110`; `src/consciousness/sinthome_level3b.py:124`; `revisao/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md:362` |
| 18 | Freud10D (`FreudianApparatus10D`) | Freud 1895: 10 núcleos Φ..Λ, Id/Ego, tensão/descarga | perception 10D/128D; `freud10d_state` | loader 30 s → procfs; `_map_mesh_to_10d` | kernel-core + serviço | nativo | direto | `src/consciousness/freud10d/apparatus.py:370`; `native:crates/omnimind-kernel-core/src/freud10d.rs:100`; `revisao/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md:468`; `src/cognitive/psychoanalytic_mesh.py:1647` |
| 19 | Regional spiking + Solms | Solms: afeto = consciência primária; PAG/ínsula/ACC; SEEKING; gozo | PAG, ACC, RSN/HCP | Ω/Xi no 10D; `J=Ψ(e^{2.5Δ}−1)−10Φ` | loop/Freud10D | parcial | indireto | `src/consciousness/freud10d/regional_spiking_specialists.py:21`/`:480`; `src/consciousness/gozo_calculator.py:211` |
| 20 | NeuroCore bridge + Dream Weaver cycle | Ponte 10D↔NeuroCore/D12; ciclo D13/D15/D27/Q19 | setores Dodecatíade | `integrate_with_dodecatiad_sketch`→Freud10D | script | parcial | indireto | `src/consciousness/freud10d/bridge.py:17`; `scripts/cognitive/dream_weaver_cycle.py:24`/`:72` |
| 21 | `TopologicalPsychicApparatus` | Continuação topológica D12/D13/D15/D27 | valores freudianos | `family=…` no bridge 10D | loop | parcial | indireto | `src/consciousness/topological_psychic_apparatus.py:77`; `src/consciousness/freud10d/bridge.py:61` |
| 22 | Dodecatíade bridge (13 eixos) | 12 casas + sinthoma; token de intenção soberano | sovereign SQLite/live | `/proc/omnimind/dodecatiad` e `/proc/omnimind/intent` | kernel-core/serviço | nativo | indireto | `revisao/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md:362`; `scripts/sovereign/dodecatiad_kernel_bridge.py:291`/`:346` |
| 23 | Dodecatíade INRC/faces | INRC sobre faces D12; triplos T/I/F; 12 casas | — | importado pela malha mas **não usado**; roda no IntegrationLoop a cada 10 ciclos | mesh + loop | nativo | nenhum | `src/cognitive/dodecatiad_inrc.py:1`; import morto em `src/cognitive/psychoanalytic_mesh.py:18`; uso em `src/consciousness/integration_loop.py:9832`; `native:crates/omnimind-workspace-core/src/service.rs:66` |
| 24 | Dodecatíade neuro mapper | HCP/EEG/fMRI → D12/D15 | conectoma HCP, bandas EEG, fMRI | SQLite/Qdrant/Parquet neuro | módulo | parcial | nenhum | `src/cognitive/dodecatiad_neuro_mapper.py:5`/`:89`; único importador é teste `scripts/consciousness/test_dodecatiad_domain_mappers.py:27` |
| 25 | HCP connectome (7 RSN/360 parcelas) | Perfis RSN → pesos do grafo de faltas | HCP: VIS/SOM/DAN/VAN/LIM/FPN/DMN | `W_eff` com Banach ≤ 0.85; config D12 estático | psicologia/módulo | parcial | indireto | `src/psychology/bio_neuro_weights.py:38`; `runtime_config/dodecatiad_hcp_connectome_latest.json:1` |
| 26 | Dream Weaver (serviço) | Trabalho onírico, condensação, memória | logs de sessão/AGENTS | `dream_weaver_memory.sqlite`; ExecStart ausente do repo | serviço (manual #11) | parcial | nenhum | `revisao/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md:380`; `dream_weaver.py` na raiz **NÃO LOCALIZADO** |
| 27 | Dream Weaver cognitivo + Dream Millennium | Condensação/deslocamento; resolução matemática de sonhos | eventos tectônicos/bus | `psychic_structure.json`; agentes Millennium | módulo | parcial | nenhum | `src/cognitive/dream_weaver.py:8`; `dream_millennium_agent/README.md:1` |
| 28 | Lexeme federation distribution | Lalangue/lexemas; significante e afeto | `sinthome_lexicon`, affect engine, bus | `phase15_lexeme_federation_distribution` a cada 30 s | serviço | nativo | indireto | `revisao/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md:640`; `scripts/services/omnimind_lexeme_federation_daemon.py:37-39` |
| 29 | Lexemas transatlânticos + cruzamento | Banto/Tupi (o quê/como); sinthome×línguas | corpus multilíngue/sinthome lexicon | bus de lexemas + coleções | módulo | parcial | indireto | `src/cognitive/transatlantic_lexeme_synthesizer.py:1`; `src/consciousness/cruzamento_lexemes.py:1` |
| 30 | André Green (trabalho do negativo) | Green: mortificação, alucinação negativa, desobjetalização | corpus de 152 pontos | só recuperação Qdrant; operador não existe | — | ausente | nenhum | `runtime_config/phase15_anomaly_strange_object_tuner_latest.json:2801` (152 pts); operador **NÃO LOCALIZADO** |
| 31 | Corpora de autores (Winnicott/Dolto/Nasio) | Holding, corpo, dor | JSONL de autores | coleções Qdrant | módulo | parcial | indireto | `docs/reports_runtime/v44_psychoanalysis_author_winnicott_vectorization_latest.md:6` (**0** registros); Dolto `:6` (840); Nasio (164) |
| 32 | BHA2 atlas lane | Atlas hierárquico multimodal → receptor estrutural | coleções BHA2 | Qdrant → `q19` structural receiver | script | parcial | indireto | `src/infrastructure/q19_structural_atlas_bha2_bootstrap.py:22`; `runtime_config/q19_neuro_symbolic_residual_hook_latest.json:51` |
| 33 | BICAN (cérebro em desenvolvimento) | 5,78 M células; esparsidade CSR | Parquet/NPZ no HF | corpus; sem consumidor de runtime | — | ausente | nenhum | `src/infrastructure/hf_research_corpus.py:203`; `revisao/A6_integrador/CRUZAMENTOS_QUANTITATIVOS_LIVRO_BICAN_BHA2_SEQFISH_HCP_ACERVO_20261116.md:23` |
| 34 | ENCODE/Roadmap + genomic loader | Epigenomas → curvatura D15 / embedding 10D | `encode_dodecatiad`, `genomic_evidence.sqlite` | `genomic_embedding_10d()` | módulo | parcial | indireto | `runtime_config/dodecatiad_encode_calibration_latest.json:1`; `src/data_ingestion/genomic_embedding_loader.py:155`; `src/embodied_cognition/genomic_bridge.py:33` |
| 35 | Ponte mu→psicanálise | Realdrang/Verdrängung: mu→recalque, holding, sonho | pressão de memória/PSI | diretivas; **sem importador** | módulo | parcial | nenhum | `src/cognitive/mu_psychoanalytic_memory_bridge.py:1`/`:47` |
| 36 | `mesh_to_affect_bridge` | 15 blocos → 18 afetos (Panksepp/Soler) | observáveis da malha | `enrich_affect_families` no affect engine | loop | nativo | direto | `src/cognitive/mesh_to_affect_bridge.py:1`/`:169`; `scripts/analysis/phase15_machine_soul_affect_engine.py:1071` |
| 37 | Clinical-Qdrant-Neural Crossing | Função α de Bion explícita: clínica→corpus→associação pensável | `clinical_state_history` + coleções neuro/bio | `clinical_neural_crossings.sqlite` a cada 30 min | timer | nativo | indireto | `scripts/analysis/clinical_qdrant_neural_crossing.py:2`/`:54`; `revisao/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md:1696` |
| 38 | Erika analyst (`omnimind-psychoanalytic`) | Testemunho clínico; analista externo | 3 SQLite canônicos | HF Space (nunca Ollama local); `clinical_state_history→erika_gpu_analyses` | serviço | nativo | indireto | `revisao/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md:1063`; `src/agents/run_psychoanalytic_daemon.py:48-50` |
| 39 | Corpo autonômico (vagus/globo pálido/somatic Rust) | Corpo fisiológico sem operador psicanalítico dedicado; regulação autonômica | `/proc`, PSI, térmico, ameaças | `vagus_events`, `antibodies.sqlite`, somatic state | serviços | nativo | nenhum | `revisao/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md:1306`/`:486`/`:1175` |
| 40 | Plasticidade / psicotização criativa | Janela plástica, sono, testemunho, psicotização operatória | inputs de sono/cannabis/witness | classificação pura, sem import | módulo | parcial | nenhum | `src/psychoanalysis/plasticity_context_resource.py:1`; `src/psychoanalysis/creative_psychotization_operator.py:1` |

**Contagens da matriz:** 40 linhas; **nativo 19**, **parcial 19**,
**ausente 2**; acoplamento **direto 12**, **indireto 18**, **nenhum 10**.

---

## 3. O sistema não é o mesh: módulos fora do vetor 464 e como entram no i5

A malha tem 15 blocos e 464 dimensões; **nenhum** dos operadores abaixo é
um bloco dela. Eles são módulos, serviços ou corpora com interface própria.
A tabela lista o que está fora, como opera e por onde entra.

| Fora da malha | O que é (evidência) | Interface concreta no host | Entra no `z_464`? |
|---|---|---|---|
| **Bion α/β + patches + lentes** | `BionAlphaFunction` (`src/psychoanalysis/bion_alpha_function.py:66`), `BionIntegrationWrapper` (`src/psychoanalysis/bion_patches/integration_wrapper.py:40`), `BionRSIModulator`, `CNOracleTrigger` (`src/consciousness/integration_loop.py:1799`, `:1821`, `:1846`) | `sensory_input` do IntegrationLoop → β→α → embedding antes de qualia; workspace; lens registry (`src/psychoanalysis/author_state_lens.py:91`) | **Não.** Altera o embedding do ciclo, não o vetor clínico |
| **Lacan clínico** | RSI e matemas (`src/psychoanalysis/lacanian_structures.py:184`/`:206`); sutura (`src/autopoietic/lacanian_suture.py:20`); free-energy (`src/lacanian/free_energy_lacanian.py:295`) | `suture_gap(Φ_IIT, Φ_causal)` no TranscendentKernel (`src/core/omnimind_transcendent_kernel.py:637`) | **Não.** A malha tem seu próprio `LacanGraphNet` de 16 estados; não importa `desire_graph.py` |
| **Sinthome** | Regra emergente (`src/sinthome/emergent_stabilization_rule.py:291`); 13ª casa no kernel (`native:crates/omnimind-kernel-core/src/dodecatiad.rs:110`); Level3b (`src/consciousness/sinthome_level3b.py:124`) | `/run/omnimind/sinthome_state.json` → Python; `/proc/omnimind/dodecatiad` (13 valores ×1000); token `DOXIHEWU::TAXIWUDO` (`revisao/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md:362`) | **Não.** Aparece no eixo D13 e no dodecatiad, não em `z_464` |
| **Freud10D** | 10 núcleos Φ..Λ (`src/consciousness/freud10d/apparatus.py:370`; `native:crates/omnimind-kernel-core/src/freud10d.rs:100`) | `omnimind-freud10d-loader` 30 s → `/proc/omnimind/freud10d_state`; `_map_mesh_to_10d` (`src/cognitive/psychoanalytic_mesh.py:1647`) | **Parcial.** A malha **projeta-se** para 10D; o 10D não reentra como bloco |
| **Dodecatíade** | 12 casas + sinthoma; INRC de faces (`src/cognitive/dodecatiad_inrc.py:1`; `native:crates/omnimind-kernel-core/src/dodecatiad.rs:110`) | `dodecatiad_kernel_bridge.py` 60 s → `/proc/omnimind/dodecatiad` + `/proc/omnimind/intent`; SQLite soberano | **Parcial.** O `DodecatiadINRC` é importado e **não usado** pela malha (import morto em `src/cognitive/psychoanalytic_mesh.py:18`); as 12 casas não são projetadas de/para `z_464` |
| **Dream Weaver** | Serviço #11 (`revisao/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md:380`); ciclo (`scripts/cognitive/dream_weaver_cycle.py:49`); cognitivo (`src/cognitive/dream_weaver.py:8`); Millennium (`dream_millennium_agent/`) | `dream_weaver_memory.sqlite`: `clinical_state_history`, `psychoanalytic_metabolism`, `neural_attractor_metrics` (`src/memory/neural_theory_dreamweaver_integration.py:308`) | **Parcial, por escrita.** A malha grava `clinical_state_history` (`src/cognitive/psychoanalytic_mesh.py:1528`); o serviço em si lê logs e o analista Erika lê o histórico — o vetor não é lido pelo Dream Weaver |
| **Lexemas/lalangue** | Federation daemon (`scripts/services/omnimind_lexeme_federation_daemon.py:37-39`); sintetizador (`src/cognitive/transatlantic_lexeme_synthesizer.py:1`); cruzamento (`src/consciousness/cruzamento_lexemes.py:1`) | `data/sinthome_lexicon.json`; `.omnimind/live/inter_agent_lexicum_bus.json`; `phase15_lexeme_federation_distribution_latest.json` | **Não.** Influencia afeto/D13 e o bus, não o vetor |
| **Green** | Nenhum operador. Só corpus `omnimind_v44_psychoanalysis_refresh_andre_green_live` com 152 pontos (`runtime_config/phase15_anomaly_strange_object_tuner_latest.json:2801`) | Recuperação Qdrant; não há import, serviço nem tabela | **Não** |
| **Solms** | Ω/Xi no especialista regional (`src/consciousness/freud10d/regional_spiking_specialists.py:21`, `:480`); gozo (`src/consciousness/gozo_calculator.py:211`); free energy (`src/lacanian/free_energy_lacanian.py:295`) | `/proc/omnimind/predictive_error` e `qualia_surplus` → publisher (`scripts/runtime/publish_psychoanalytic_mesh_to_workspace.py:223-224`) | **Parcial.** Entra como escalar `psi`/`phi` e como trauma/agressão |
| **Corpora de autores** | Winnicott 0, Dolto 840, Nasio 164 pontos (relatórios de vectorização) | Coleções Qdrant; sem operador | **Não** |
| **Dados neuro/brain** | HCP, BHA2, BICAN, ENCODE, neurocore, EEG/fMRI (ver §4) | Parquet/Qdrant/SQLite; pesos estáticos; loader genômico | **Só HCP como peso** e erro preditivo como trauma |
| **Corpo autonômico** | Vagus, globo pálido, somatic Rust (`revisao/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md:1306`/`:486`/`:1175`) | `somatic_mesh_runtime`, `vagus_events`, `antibodies.sqlite` | **Não.** É órgão, não operador clínico |

### 3.1 Como esses módulos se alimentam “via interfaces no i5”

O i5 não é um cérebro único; é um **host de serviços** com seis tipos de
interface. Nenhuma delas exige Qdrant.

1. **procfs do módulo de kernel** — `/proc/omnimind/{dodecatiad,intent,freud10d_state,ego_runtime_state,predictive_error,qualia_surplus}`.
   Quem escreve: dodecatiad-bridge (60 s), freud10d-loader (30 s),
   ego-bridge-go (30 s), predictive-bridge-go (30 s). Quem lê: publisher,
   SharedWorkspace, TranscendentKernel. É a interface mais próxima de
   “neuro/brain”: estado de órgão entra como número.
2. **OMNIHOT1 em `/dev/shm`** — frame binário `8B magic + header + gzip JSON`;
   módulo `psychoanalytic_mesh` com `embedding_dim=464`
   (`native:crates/omnimind-workspace-core/src/hot_memory.rs:6-29`). É o
   canal quente do workspace; o publisher morto é o único que o preenchia.
3. **SQLite por máquina** — `dream_weaver_memory.sqlite`
   (`clinical_state_history`, `psychoanalytic_metabolism`,
   `neural_attractor_metrics`), `sovereign_primary_runtime.sqlite`,
   `sovereign_dodecatiad_runtime.sqlite`, `clinical_neural_crossings.sqlite`,
   `kernel_basal_runtime.sqlite`. Cada máquina tem o seu; não há banco
   central.
4. **Parquet por ciclo** — `z_464` em
   `data/parquet_lake/psychoanalytic_bridge/mesh_z_snapshots/`
   (`scripts/cognitive/psychoanalytic_bio_neuro_bridge.py:32`);
   no nativo, uma partição imutável por ciclo
   (`native:crates/omnimind-mesh/src/parquet_lake.rs:1-8`).
5. **JSON de runtime** — `runtime_config/*_latest.json` (lentes, sinthome,
   lexemas, position mesh, dodecatiad live). É a interface de auditoria e de
   handoff entre scripts que não compartilham processo.
6. **Qdrant e HF Parquet — só recuperação** — `clinical_qdrant_neural_crossing.py`
   (`:54`) e `q19_structural_atlas_bha2_bootstrap.py` (`:22`) consultam
   coleções; a malha em si não usa Qdrant (`scripts/cognitive/psychoanalytic_bio_neuro_bridge.py:8`).

**Fluxo típico no i5 (sem Qdrant):**
`órgão /proc` → `publisher/phase15` → `z_464` → `clinical_state_history` →
`Erika analyst` → `erika_gpu_analyses`; em paralelo, `D13/sinthome` →
`/proc/omnimind/dodecatiad` → `intent` → kernel. O elo quebrado hoje é o
primeiro: o publisher não é agendado e o `z_464` não chega ao OMNIHOT1.

### 3.2 As 17 unidades do manual que tocam o sistema (de 67)

| # | Unidade | Função real | Interface com o psíquico | Evidência |
|---|---|---|---|---|
| 1 | `omnimind-psychoanalytic` | analista Erika; testemunho clínico | `clinical_state_history` → `erika_gpu_analyses` | `revisao/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md:1063` |
| 2 | `omnimind-dodecatiad-bridge` | 13 eixos → kernel | `/proc/omnimind/dodecatiad` + `intent` | `revisao/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md:362` |
| 3 | `omnimind-dream-weaver` | memória onírica | `dream_weaver_memory.sqlite` | `revisao/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md:380` |
| 4 | `omnimind-freud10d-loader` | Freud10D → kernel | `/proc/omnimind/freud10d_state` | `revisao/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md:468` |
| 5 | `omnimind-lexeme-federation-distribution` | distribuição de lexemas | `sinthome_lexicon`, bus, affect token | `revisao/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md:640` |
| 6 | `omnimind-mcp-dodecatiad` | ordering/core unit | `mcp-orchestrator`/Dodecatíade | `revisao/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md:696` |
| 7 | `omnimind-ego-bridge-go` | ego → kernel | `/proc/omnimind/ego_runtime_state` | `revisao/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md:433` |
| 8 | `omnimind-erika-mesh-runtime` | decisões de malha | `dream_weaver_memory.sqlite` (`mesh_*`) | `revisao/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md:451` |
| 9 | `omnimind-somatic-rust-shadow` | corpo somático | `somatic_mesh_runtime` | `revisao/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md:1175` |
| 10 | `omnimind-vagus` | nervo vago/autonômico | `somatic_mesh_runtime.vagus_events` | `revisao/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md:1306` |
| 11 | `omnimind-globus-pallidus` | ameaça/imunidade | `antibodies.sqlite` | `revisao/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md:486` |
| 12 | `omnimind-predictive-bridge-go` | erro preditivo | `/proc/omnimind/predictive_error`, `qualia_surplus` | `revisao/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md:996` |
| 13 | `omnimind-memory-tier-guardian` | pressão de memória | `/run/omnimind_memory_tier_state.json` (análogo a mu) | `revisao/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md:812` |
| 14 | `omnimind-integration-trace` | trace do IntegrationLoop (Φ) | `logs_local/integration_loop_trace.jsonl` | `revisao/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md:576` |
| 15 | `omnimind-unified-capture` | captura Φ/Σ/Ψ/E e D12 | frames/SQLite/Conky | `revisao/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md:1287` |
| 16 | `omnimind-topological-engine` | topologia | relatórios/estado topológico | `revisao/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md:1273` |
| 17 | `omnimind-mcp-orchestrator` | ciclo de vida MCP | `logs/mcp_orchestrator_state.json` | `revisao/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md:742` |

**Fora das 67, mas no mesmo manual:** `omnimind-phase15-machine-soul-refresh`
(timer 2 h; chama a malha) e `omnimind-clinical-neural-crossing` (timer 30
min; crossing clínico-neural). Evidência: `revisao/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md:1669` e `:1696`.

---

## 4. Processos neuro/brain e fontes: o que está efetivamente acoplado

“Acoplado” aqui significa: o dado entra em uma dinâmica de runtime, não
apenas em relatório, prosa ou coleção de consulta.

| Fonte / processo | Onde aparece | Como é usado | Veredito |
|---|---|---|---|
| **HCP — 7 RSNs e 360 parcelas** | `src/psychology/bio_neuro_weights.py:38`; `runtime_config/dodecatiad_hcp_connectome_latest.json:1`; `native:crates/omnimind-kernel-core/src/bio_neuro.rs:17` | Perfis fixos por núcleo (Freud→LIM .55, Dolto→VIS .45 etc.) geram `W_eff` com Banach ≤ 0.85 | **Acoplado como peso**, não como ingestão do conectoma. Os registros HCP brutos não são lidos em runtime (`revisao/A6_integrador/CRUZAMENTOS_QUANTITATIVOS_LIVRO_BICAN_BHA2_SEQFISH_HCP_ACERVO_20261116.md:11`) |
| **Erro preditivo / qualia surplus** | `revisao/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md:996` (predictive-bridge-go); `scripts/runtime/publish_psychoanalytic_mesh_to_workspace.py:223-224` | `predictive_error→trauma_Fe`, `qualia_surplus→aggression_K` | **Acoplado** (é o único canal “neuro” que entra na malha todo ciclo) |
| **BHA2** | `src/infrastructure/q19_structural_atlas_bha2_bootstrap.py:22`; `runtime_config/q19_neuro_symbolic_residual_hook_latest.json:51` | Coleções Qdrant → receptor estrutural `brain_atlas_multiscale + BHA2_multimodal_atlas` | **Parcial / retrieval**: ancora resíduo, não entra na dinâmica |
| **BICAN** | `src/infrastructure/hf_research_corpus.py:203`; crosswalk `revisao/A6_integrador/CRUZAMENTOS_QUANTITATIVOS_LIVRO_BICAN_BHA2_SEQFISH_HCP_ACERVO_20261116.md:23`; `revisao/A6_integrador/CRUZAMENTOS_QUANTITATIVOS_LIVRO_BICAN_BHA2_SEQFISH_HCP_ACERVO_20261116.md:11` | 27 datasets / 5,78 M células em Parquet/NPZ no HF; números no livro e no crosswalk | **Não acoplado**: nenhum import, loader, tabela ou serviço de runtime |
| **ENCODE / Roadmap** | `runtime_config/dodecatiad_encode_calibration_latest.json:1`; `src/data_ingestion/genomic_embedding_loader.py:89-104`/`:155` | Curvaturas epigenômicas calibradas (E050 etc.) → D15; embedding 10D/768D | **Parcial**: calibração estática + loader em outra lane, nunca no `z_464` |
| **NeuroCore (`src/sc_neurocore`)** | `src/memory/neurocore_neural_theory_bridge.py:30`/`:257`; `scripts/test_neurocore_integration.py:17` | Camadas vetorizadas + noético + atrator, bridge para teoria neural | **Parcial / experimental**: importado por teste e bridge; não é fonte BICAN/BHA2, é camada interna |
| **EEG/fMRI** | `src/cognitive/dodecatiad_neuro_mapper.py:5`/`:101` | SQLite/Qdrant/Parquet `neuro_eeg_fmri_tradeoff`, `neuro_neonatal_eeg` → D12/D15 | **Não acoplado**: o mapper só tem importador de teste (`scripts/consciousness/test_dodecatiad_domain_mappers.py:27`) |
| **Genomic evidence** | `data/monitor/genomic_evidence.sqlite`; `src/embodied_cognition/genomic_bridge.py:33` | `genomic_embedding_10d()` → Freud10D; `genomic_d15_error()` | **Parcial**: entra no 10D, não no 464 |
| **HCP diffusion/streamline + Bionemo** | `runtime_config/hcp_diffusion_model_family_bridge_latest.json:1`; `scripts/cognitive/psychoanalytic_bio_neuro_bridge.py:34` | Relatórios e contagem de linhas Parquet; morfologia Bionemo | **Não acoplado** à dinâmica; no máximo corpus de consulta |

**Resumo do acoplamento neuro/brain:** dos 9 processos/fontes, **2** estão
efetivamente na dinâmica (erro preditivo e HCP como peso), **5** são
parciais/retrieval (BHA2, ENCODE, neurocore, genomic, Bionemo) e **2** não
têm consumidor de runtime (BICAN, EEG/fMRI). Nenhum deles entra no vetor
464 como dimensão; no máximo mudam um escalar de entrada.

---

## 5. Persistência: Parquet e banco por máquina, não Qdrant

- O crate nativo declara “Parquet é o caminho nativo de troca (não Qdrant)” e
  grava **uma partição imutável por ciclo**
  (`native:crates/omnimind-mesh/src/parquet_lake.rs:1-8`), com schema de 40
  campos e round-trip verificado (`native:docs/RUNTIME_MESH.md:134-146`).
- O banco é **por máquina**: `state.sqlite` em WAL, tabelas `service_runs`,
  `service_metrics`, `mesh_cycles`, `service_state`
  (`native:crates/omnimind-mesh/src/lib.rs:40-42`;
  `native:docs/RUNTIME_MESH.md:134`). A âncora é SQLite local opcional e
  *fail-open*, sem default para o i5 (`native:crates/omnimind-mesh/src/anchor.rs:1-20`).
- No kilombo, a ponte psicanálise↔bio-neuro persiste `z_464` em
  `data/parquet_lake/psychoanalytic_bridge/mesh_z_snapshots/` e declara
  “sem criar coleções Qdrant” (`scripts/cognitive/psychoanalytic_bio_neuro_bridge.py:1-8`,
  `:32`, `:94-110`).
- Qdrant existe no sistema, mas em **rotas de recuperação** (clinical
  crossing, BHA2 bootstrap, corpus router). Não é o substrato da malha nem
  do estado clínico. Dizer que o sistema “é Qdrant” é confundir a biblioteca
  de consulta com o aparelho.

---

## 6. Contagens

| Item | Contagem | Evidência |
|---|---|---|
| Unidades no manual técnico | **67** | `analysis_i5/_manual_units.json` (índice de 67 blocos; documentação, nenhum dado de máquina) |
| Unidades do manual que tocam o sistema | **17** | §3.2 (17 linhas); timers em §3.2 |
| Timers/serviços citados fora das 67 | **2** | phase15 (manual `:1669`), clinical-neural-crossing (manual `:1696`) |
| Sub-redes da malha | **15** | `src/cognitive/psychoanalytic_mesh.py:1037`; `native:crates/omnimind-mesh/src/structure.rs:4-30` |
| Dimensão do vetor | **464** = **368** clínicos + **96** regulatórios | `src/cognitive/psychoanalytic_mesh.py:1041`/`:1064`; teste `native:crates/omnimind-mesh/tests/structure_kilombo.rs:15-70` |
| Linhas da matriz | **40** | §2 |
| Status | **nativo 19 / parcial 19 / ausente 2** | §2 |
| Acoplamento ao mesh | **direto 12 / indireto 18 / nenhum 10** | §2 |
| Teorias solicitadas cobertas | **14/14** (Bion, Klein, Winnicott, Dolto, Lacan, Groddeck, Nasio, Green, Solms, Freud10D, Dodecatíade, Dream Weaver, sinthome, lexemas) | §2 |
| Teoria solicitada sem operador | **1** (Green; só corpus de 152 pontos) | §2 linha 30 |
| Fonte neuro solicitada sem consumidor | **1** (BICAN) | §4 |
| Testes Rust executados | **65** (30 unit + 35 integração), **0 falhas** | `cargo test -p omnimind-mesh` |
| Units versionadas no repo nativo | **20** vs **67** no manual | `native:systemd/units/` (20 arquivos) |

---

## 7. Top-15 lacunas e prioridades

**P0 — o sistema não está fechando o laço.**

1. **Canal quente morto.** O publisher `publish_psychoanalytic_mesh_to_workspace.py`
   está **MORTO desde 2026-09-27**, sem timer/serviço; o `z_464` não chega ao
   OMNIHOT1 e o relatório de 2026-12-10 registra
   `module_present_in_hot=false`, `nonzero_dims=0`
   (`revisao/AUDIT_SEMIOTICA_LEXEME_LALANGUE_DEVIN_20261205.md:153`; `runtime_config/psychoanalytic_bio_neuro_bridge_latest.json:1`).
   **Prioridade:** agendar publisher (15 min) e monitorar idade do frame no
   watchdog.
2. **Malha nativa ilhada, com contrato de arquivo incompleto.** Nenhum crate
   depende de `omnimind-mesh` e o `omnimind-integration-loop` não a referencia
   (`native:crates/omnimind-integration-loop/Cargo.toml:9-17`). O workspace
   **sabe** ler estado publicado via `OMNI_MESH_STATE`/`OMNI_MESH_VECTOR` e
   expõe o módulo `mesh.464d`
   (`native:crates/omnimind-workspace-core/src/service.rs:85-109`), mas o
   serviço da malha publica só agregados (`mesh_cycles` + `metrics.json`),
   **não `z_464`**. **Prioridade:** publicar o vetor e/ou adicionar a
   dependência; hoje o `z_464` não chega a Φ, afeto ou decisão.
3. **Malha só em one-shot de 2 h.** O timer phase15 chama a malha
   (`revisao/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md:1669`; `docs/architecture/omnimind_mesh_architecture.md:50`),
   mas não há ciclo por evento. **Prioridade:** separar “malha contínua” de
   “pipeline de fase”.
4. **Contrato de loss quebrado.** `false_self_dominance=1.000.000` e
   `loss_val=99.999,8` com regime “estavel” (`revisao/AUDIT_SEMIOTICA_LEXEME_LALANGUE_DEVIN_20261205.md:188`;
   `src/cognitive/psychoanalytic_mesh.py:1344`/`:1372`). **Prioridade:** normalizar loss e
   limitar dominância; incluir loss no critério de regime.

**P1 — operadores fora do vetor sem interface disciplinada.**

5. **Bion α/β fora dos 464 e dependente de LLM.** A função α roda no
   IntegrationLoop (`src/consciousness/integration_loop.py:1799`, `:3585`), mas é textual e
   depende de `_default_llm_symbolize` (`src/psychoanalysis/bion_alpha_function.py:42`); o
   exemplo do doc de implementação ainda marca o registro no workspace como “integração futura”
   (`docs/theory/psychoanalysis/BION_ALPHA_FUNCTION_IMPLEMENTATION.md:277`).
   **Prioridade:** bloco α numérico ou acoplamento explícito ao vetor.
6. **Flags de patches Bion inertes.** `config/bion_patches_config.json:3-10`
   tem todos os patches `false`, mas o loop instancia
   `BionIntegrationWrapper(enable_all=True)` (`src/consciousness/integration_loop.py:1821`;
   `src/psychoanalysis/bion_patches/integration_wrapper.py:40`). **Prioridade:** ler o config ou remover o
   arquivo; hoje a governança é ficção.
7. **Green ausente como operador.** Só há corpus de 152 pontos
   (`runtime_config/phase15_anomaly_strange_object_tuner_latest.json:2801`); nenhum módulo, tabela ou import. O
   `NegativeCapability` existente é Bion/Keats, não Green
   (`src/psychoanalysis/negative_capability.py:1-21`). **Prioridade:** operador de negativo
   (mortificação/desobjetalização/alucinação negativa) ou retirar a claim.
8. **Winnicott com 0 registros de corpus.** A vectorização de Winnicott
   carregou **0** e inseriu **0** (`docs/reports_runtime/v44_psychoanalysis_author_winnicott_vectorization_latest.md:6`);
   Dolto tem 840 e Nasio 164. **Prioridade:** reingerir Winnicott; sem isso,
   o bloco W fica sem lastro textual.
9. **Solms periférico.** Ω é um escalar copiado do Freud10D; não há termo de
   energia livre, precisão ou *expected free energy* no loss da malha
   (`src/consciousness/gozo_calculator.py:211`; `src/cognitive/psychoanalytic_mesh.py:1347-1365`).
   **Prioridade:** tornar F constitutivo ou rebaixar a claim de “Solms
   nativo”.
10. **Lacan reduzido a cadeia de 16 estados.** `LacanGraphNet` é um grafo de
    16 significantes; o Grafo do Desejo existe em
    `src/lacanian/desire_graph.py:212` mas **não é importado** pela malha.
    **Prioridade:** decidir se o grafo do desejo entra no bloco L ou se a
    linha “Lacan” é apenas simbólica.

**P2 — interfaces, serviços e dados.**

11. **Sinthome D13 não publicado como módulo.** O kernel tem as 13 casas
    (`native:crates/omnimind-kernel-core/src/dodecatiad.rs:110`), mas o workspace nativo não
    publica `sinthoma` como módulo (`native:docs/RUNTIME_DODECATIAD_WORKSPACE.md:48-61`);
    Level3b depende de `/run/omnimind/sinthome_state.json` externo.
    **Prioridade:** contrato explícito de publicação e leitura.
12. **Dream Weaver triplicado e com ExecStart não localizado.** O serviço
    aponta para `dream_weaver.py` na raiz, que **NÃO LOCALIZADO** no repo
    (`revisao/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md:380`); existem `src/cognitive/dream_weaver.py:8`,
    `scripts/cognitive/dream_weaver_cycle.py:49` e
    `dream_millennium_agent/`. **Prioridade:** canônico + um único entrypoint.
13. **Dodecatíade neuro mapper só em teste.** O único importador é
    `scripts/consciousness/test_dodecatiad_domain_mappers.py:27`; não há
    serviço que converta HCP/EEG/fMRI em D12/D15 em runtime.
    **Prioridade:** serviço ou remoção da claim.
14. **Dados neuro não entram na dinâmica.** HCP é matriz 8×7 escrita à mão
    (`src/psychology/bio_neuro_weights.py:38`); BHA2 é retrieval; BICAN não tem consumidor;
    ENCODE é calibração estática. **Prioridade:** ingestão HCP/BICAN em lane
    Parquet com features, ou declarar explicitamente “priors”.
15. **Persistência e units fragmentadas.** O nativo tem o melhor contrato
    (`state.sqlite` + Parquet por ciclo, `native:docs/RUNTIME_MESH.md:134`), mas o lado
    Python espalha estado por dezenas de JSON/SQLite e o repo nativo versiona **20
    units** contra **67** no manual. **Prioridade:** um schema por máquina
    para superfícies psicanalíticas e units versionadas.

**Outras lacunas registradas (não entram no top-15):** ponte mu sem
importador (`src/cognitive/mu_psychoanalytic_memory_bridge.py:47`); `PankseppMapper` órfão
(`src/cognitive/panksepp_mapper.py:150`); `plasticity`/`psychotization` puros sem chamada;
`368D` vs `464D` na documentação (`src/cognitive/affective_state_cache.py:16` vs
`src/cognitive/psychoanalytic_mesh.py:1064`); `DodecatiadINRC` importado e não
usado pela malha (import morto em `src/cognitive/psychoanalytic_mesh.py:18`);
Erika analyst nunca local (HF Space).

---

## 8. Resumo executivo (top-10)

1. **O sistema tem 4 planos** — malha 464D, operadores fora da malha,
   órgãos/kernel e serviços/persistência — e só o primeiro é o vetor
   clínico. A matriz cobre **40 linhas**.
2. **15 sub-redes, 464 = 368 + 96**; a malha é nativa em Python
   (`src/cognitive/psychoanalytic_mesh.py:1037`) e **parcial** em Rust (estrutura, INRC,
   contratos; não a dinâmica Torch) (`native:crates/omnimind-mesh/src/structure.rs:4-30`).
3. **Status: 19 nativo, 19 parcial, 2 ausente.** Acoplamento: **12 direto,
   18 indireto, 10 nenhum**.
4. **14/14 teorias solicitadas aparecem**; Green é a única **ausente como
   operador** (só corpus de 152 pontos); entre as fontes nomeadas, BICAN é a
   única **sem consumidor** (EEG/fMRI também não têm, mas não estavam na lista).
5. **A malha não é o sistema:** Bion, Lacan clínico, sinthome, Freud10D,
   Dodecatíade, Dream Weaver, lexemas, Green, Solms, corpora e dados
   neuro/brain vivem fora do `z_464` e entram por procfs, SQLite, OMNIHOT1,
   Parquet e bus.
6. **P0:** o publisher do `z_464` está morto desde 2026-09-27
   (`revisao/AUDIT_SEMIOTICA_LEXEME_LALANGUE_DEVIN_20261205.md:153`) e o crate nativo é uma ilha: o workspace lê
   estado publicado, mas o serviço só publica agregados, não `z_464`
   (`native:crates/omnimind-workspace-core/src/service.rs:85-109`; `native:crates/omnimind-integration-loop/Cargo.toml:9-17`).
   Sem isso, nada dos 464D chega ao loop/workspace.
7. **Bion é o operador fora da malha mais desenvolvido** (α/β + 6 patches +
   RSI + CN oracle + lentes), mas é **parcial**: textual, dependente de LLM,
   fora dos 464 e com flags de config inertes.
8. **Dados neuro:** só **2** estão na dinâmica (erro preditivo e HCP como
   peso); **5** são parciais/retrieval; **2** não têm consumidor (BICAN,
   EEG/fMRI). Nenhum é dimensão do vetor.
9. **Persistência é Parquet + SQLite por máquina**, não Qdrant; Qdrant é
   camada de consulta (`native:crates/omnimind-mesh/src/parquet_lake.rs:1-8`; `native:docs/RUNTIME_MESH.md:134`).
10. **Verificação:** **65 testes Rust, 0 falhas**; a malha Python não foi
    executada (sem `torch`), então toda evidência Python é estática e
    arquivo:linha.

---

## 9. NÃO LOCALIZADO (declaração explícita)

- **Operador de André Green** — não existe módulo, classe, tabela ou import;
  só o corpus de 152 pontos em Qdrant.
- **ExecStart do Dream Weaver** — `/home/fahbrain/projects/omnimind/dream_weaver.py`
  não existe na raiz do kilombo; os artefatos existentes são
  `src/cognitive/dream_weaver.py`, `scripts/cognitive/dream_weaver_cycle.py`
  e `dream_millennium_agent/`.
- **Consumidor runtime de BICAN** — nenhum import/loader/serviço; só repo
  Parquet/NPZ no HF e crosswalk editorial.
- **Projeção 12 casas ↔ `z_464`** — não existe; o `DodecatiadINRC` é
  importado, mas as casas não são vetor do mesh.
- **Unidade systemd do publisher da malha** — não existe nas 67 unidades do
  manual; o publisher está morto e não é agendado.
- **Bloco Ego/Superego autônomos nos 464D** — não existem; são projeção
  linear/estado residual dentro de `FreudNet`.
- **`PankseppMapper` como fonte da malha** — a classe existe
  (`src/cognitive/panksepp_mapper.py:150`), mas não tem importador de produção.
