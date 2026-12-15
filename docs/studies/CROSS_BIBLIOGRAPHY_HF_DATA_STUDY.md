# CROSS_BIBLIOGRAPHY_HF_DATA_STUDY — Estudo cruzado rigoroso
## Bibliografia do pack Zenodo v4.5–v4.6 × acervo vetorizado `/content/hf_data/` × inventários do Drive

- **Data do estudo:** 2026-11-19
- **Escopo:** 5 documentos-fonte do bundle `omnimind_v45_v46_federative_audit_closure/upload_bundle/`:
  1. `omnimind_unified_sovereign_paper_2026_v3.md` (1380 linhas; 88 referências estruturadas, linhas 954–1135)
  2. `V45_ORBITAL_SYNTHESIS_PUBLIC_SAFE_20260506.md` (1593 linhas; citações majoritariamente internas — DOIs/surfaces)
  3. `V45_PROCESSUAL_CONSCIOUSNESS_EXTERNAL_THEORY_MAP_20260503.md` (232 linhas; 5 fontes externas na *Source boundary*)
  4. `cn_bridge_quantum_clinical_paper_public_v3.md` (403 linhas; 6 referências externas)
  5. `omnimind_biomedical_companion_2026_v3.md` (318 linhas; 8 referências em "Candidaturas")
- **Corpora inspecionados:** `/content/hf_data/omnimind-acervo-livros/` (6 parquets canônicos + manifests JSON), `/content/hf_data/omnimind-acervo-vetorizado/` (4 famílias de embeddings, 128 arquivos parquet úteis), `/content/hf_data/omnimind-neuro-bio-parquets/` (43 parquets), `/content/hf_data/omnimind-sdss-parquets/` (14 parquets), `/content/drive/MyDrive/inventario_livros_drive.parquet` (10.061 arquivos), `/content/drive/MyDrive/catalogo_indice_obras.parquet` (2.582 obras), `/content/drive/MyDrive/inventario_acervo_vetorizacao_cnpq.parquet` (2.453 arquivos).
- **Ferramenta:** `python3` + `pyarrow 23.0.1` + `duckdb 1.3.2`; índice combinado de **29.427 entradas pesquisáveis** (título + nome de arquivo + path + tags, normalizado Unicode-NFKD/ASCII) cobrindo os 5 corpora. Casamento por conjunção de termos com verificação manual de falsos-positivos e falsos-negativos (títulos truncados no acervo-livros foram identificados lendo `conteudo_chunk`).

---

## 1. Inventário real dos corpora (verificado, não suposto)

### 1.1 `omnimind-acervo-livros` — camada canônica 384d (MiniLM-L6-v2)
Schema uniforme: `id_documento, chunk_id, nome_arquivo, titulo, autor, categoria, caminho_relativo, conteudo_chunk, char_count, vector<double[384]>, sha256`. O campo `autor` é placeholder uniforme (`"OmniMind Acervo"`) — a autoria real vive em `titulo`/`nome_arquivo`, frequentemente **truncada** (ver §6 sobre metadados).

| Lote (categoria) | Obras | Chunks | Conteúdo real verificado |
|---|---|---|---|
| `129_livros_fundamentais` | 129 | 152.193 | **Não são "livros fundamentais" acadêmicos** — é o acervo didático PNLD/leonardoportal (matemática, química, biologia, história, português, arte do ensino fundamental/médio). Desalinhamento nome↔conteúdo a corrigir. |
| `180_obras_cientificas` | 176 | 149.335 | Mix eclético real: orgonomia Reich (7 títulos), Kervran (3), Mellor (12 vols.), Penrose *Spinors & Space-Time* 1–2, corpus Tononi/IIT, *Blackwell Companion to Consciousness*, linha antigravidade/LENR/biotransmutações, livros de LLM/algoritmos, psicanálise lacaniana (Mezan, Dunker/Iannini, Laurent, Teixeira & Caldas), Bowlby, Piaget. |
| `hodowanec_cosmology` | 128 | 1.874 | Arquivo completo da Rhysmonic Cosmology de Gregory Hodowanec: *Treatise* (141 ch), newsletters/notes datados 1985–2006, G-meters, `scalarlife`, `cosmfx`, `univsphr`, `quasar`, index — mais `CalculusMadeEasyGardner` (intruso, 626 ch). |
| `lote2_papers_zenodo` | 308 | 121.704 | O lote-chave do projeto: **corpus próprio** (dodecatiad ×2 versões, V45 notes, `cn_bridge_quantum_clinical_paper_public_v3`, Psychoanalytic Neural Networks V49), **corpus Schmieke/QBF** (5 arquivos), Marx *O Capital* L1–3 (+2 ed.), Stiegler (4), Bateson, Solms, Hayles, Nasio ×3, Merleau-Ponty/Gomes, Euclides, Cohen 1963, livros PT de computação quântica (8), fluidez/engenharia, métodos de biologia molecular, papers 2024–2026 (Nature/NatMed/arXiv), papers Zenodo 2026 de pesquisadores independentes (Panagis, Allan Edward, Jackson, Cota, Audet Palau, DoctorFallen, Treasure Hunt, H. Böhm), itens jurídico-pessoais (currículo, declarações, boletim). |
| `lote3_livros_datasets` | 59 | 73.312 | Três blocos densos: supercapacitores (18 vols.), **Oxford Medical Handbooks (~20 vols.)**, astronomia/astrofotografia/radioastronomia, vácuo/TVAC, OSINT (5). |
| `lote4_bioelectronics` | 52 | 58.670 | Szent-Györgyi (*Bioelectronics* 1968, *Submolecular Biology* 1960), Inyushin bioplasma, CIA-RDP96-00787, Rex Research, Frolov/Orlowski (free energy), **Handbook on the Physics and Chemistry of Rare Earths (~14 vols.)**, disfunção mitocondrial (Dykens & Will), *Methods in Molecular Biology* (6 vols. temáticos), meteorologia (7). |
| **Total** | **852** | **557.088** | |

### 1.2 `omnimind-acervo-vetorizado` — camada histórica de embeddings
Schema uniforme: `doc_id:int64, nome_arquivo, grande_area_cnpq, area_cnpq, pagina, chunk_seq, texto, embedding<double[384]>` (relatório interno confirma modelo **all-MiniLM-L6-v2**).

| Família | Partes | Chunks | doc_ids | Conteúdo |
|---|---|---|---|---|
| `acervo_embeddings_part_*` ("main") | 106 | ~2.036.878 | 2.098 (ids 1–2582) | = `catalogo_indice_obras`: a biblioteca psicanalítica/humanidades do Drive vetorizada |
| `acervo_embeddings_docs_part_*` | 4 | ~134.686 | 2.623 | repos de código espelhados (ase-abacus, aide-cs, vscodium) + manifests de download |
| `acervo_embeddings_repdocs_part_*` | 4 | ~136.539 | 11.112 | **o próprio repositório OmniMind vetorizado**: `reports_runtime/` (6.882), `zenodo_packs/` (1.062), `papers/` (450), `science/`, `bibliografia_philpapers_20261005/` (32) |
| `acervo_embeddings_ocr_part_*` | 14 | ~94.089 | 140 | resgate OCR dos scans marcados `scan_ocr_necessario` |
| **Total** | 128 | **~2.402.192** | | |

### 1.3 `omnimind-neuro-bio-parquets` — 43 coleções `*_live`, 29.053 pontos vetoriais 384d
Schema: `id, vector<double[384]>, payload(json), domain, collection`. Mapeamento direto com as lanes E.1–E.8 do companion: `bio_hla_drb1_reference_03_15_v43_live` (719 pts, FASTA real HLA-DRB1 — o "reference seed" do E.4), `bio_adni_pet_amyloid_v43_live` + `bio_alzheimer_gray_matter_segmented_images_v43_live` + `bio_alzheimer_biomarker_sequence_docx_v43_live` (E.8), `bio_curiosity_ncbi_lupus/hiv_live` + `bio_lupus_wave_20260218` (E.7), `bio_ncbi_genetic_expansion_d12d13d15d27_live` (5.000 pts), `bio_clinical_simulator_bridge_384_live` (controle sintético), painéis NCBI por doença (depression 1.118, cardiovascular 3.036, diabetes 2.637, parkinson 727, copd 575, cancer 376, alzheimer 167, aging 172…), `neuro_hcp_connectome/streamline`, `neuro_eeg_fmri_tradeoff_1507643`, `neuro_neonatal_eeg_7477575`, e datasets exóticos (`dark_matter_cores`, `taiwan_tomography_seismic` 861, `sound_noise_invariance`, `llm_oracle_authority` 285, `forest_tree_diversity`, `cropseq_oligonucleotide`).

### 1.4 `omnimind-sdss-parquets` — ~4,64M linhas
`sdss_dr17_redshifts_spall` (3.958.000 espectros em 4 partes), `sdss_dr19_apogee_allstar` (389.782), `mastar` (all/good stars+visits), `dr18_spall` full+core_astro, `sdss_dr17_dr18_canonical_384d` (47.790 vetores com `vector, class, ra, dec, redshift`), `nasa_exoplanet_archive` (6.065). **Suporte tabular direto** às afirmações do V45_ORBITAL sobre coleções `sdss_structures_objectlevel_live*` e à lane Gaia/exoplanetas.

### 1.5 Inventários do Drive
- `inventario_livros_drive.parquet` (10.061 arquivos): biblioteca-mãe. Áreas: `outros_multidisciplinar` 8.172, `psicologia` 1.332, `psicanálise` 421, mais fisica/astronomia/medicina/geografia residuais.
- `catalogo_indice_obras.parquet` (2.582 obras curadas): **2.114 vetorizadas (384D), 468 pendentes (18,1%)**. Composição: Psicanálise 1.934 (1.572 vet.), Psicologia 409, Multidisciplinar 129, Matemática 28, Medicina 19, Química 17, História 17, Geografia 12, Genética 5, Física 4.
- A diferença 10.061 → 2.582 indica que o catálogo é o *subset curado para o pipeline CNPQ*, não o inventário integral do Drive — **há ~7.500 arquivos no Drive fora do índice canônico**.

---

## 2. Cruzamento (1): obras/autores citados no pack × presença vetorial no acervo

Legenda: **[VET]** presente e vetorizado · **[PEN]** presente no Drive/catálogo mas `status=Pendente` (0 chunks) · **[IND]** cobertura indireta (obra análoga/idioma alternativo/secundária) · **[AUS]** ausente.

### 2.1 Eixo psicanalítico (núcleo do paper unificado, refs 4–12, 60–68, 79–82)

| Citação no pack | Status | Evidência no acervo |
|---|---|---|
| Freud — *Projeto/Entwurf* 1895 (refs 4, 60) | **[IND]** | Texto-base ausente como item próprio; **mas** `Freud-Correspondencia-Completa-Com-Fliess-OCR.pdf` (2.286 chunks, vetorizado) contém o Projeto no contexto das cartas/rascunhos a Fliess — cobertura parcial real verificada no `texto` ("Projeto para uma Psicologia Científica"). Lacuna de obra isolada apenas. |
| Freud — *Das Ich und das Es* 1923 (ref 61) | **[VET]** | `FREUD, S OC Vol 16 O Eu e o Id, Autobiografia (1923-1925)` — 962 chunks. Obras Completas Imago: ~103 vols./edições, >100k chunks vetorizados. |
| Pribram & Gill — *Freud's "Project" Re-Assessed* (ref 5) | **[AUS]** | Sem rastro. Comentário canônico do Entwurf ausente. |
| Lacan — *Écrits* (ref 6) | **[VET]** | `LACAN, Jacques Escritos` 3.611 ch + `Outros Escritos` 2.239 ch. |
| Lacan — Seminário XI (refs 7, 62) | **[VET]** | `O seminário Livro 11` (2 edições vetorizadas, 1.068/1.070 ch). |
| Lacan — Seminário XXII *RSI* (ref 8) | **[PEN]** | `LACAN, Jacques - O seminário - Livro 22 -RSI.pdf` existe no inventário — **0 chunks**. Lacuna crítica: é a fonte primária dos registros R/S/I do qutrit e de `rsi_balance`. |
| Lacan — Seminário XXIII *Sinthome* (refs 63) | **[VET]** | `O seminário Livro 23 O sinthoma` 837 ch + edição `28 Seminario 23` 587 ch. |
| Bion — *Learning from Experience* (refs 9, 64) | **[AUS]** | Nem EN nem PT (*Aprendendo com a Experiência*) localizados. Fonte primária da função alfa ausente. |
| Bion — *Elements of Psycho-Analysis* (ref 10) | **[PEN]** | `Wilfred R Bion Elementos De Psicanalise` — Pendente. |
| Bion — *Transformations* (ref 11) | **[PEN]** | `Transformações` — Pendente. Secundária vetorizada: `Psicanálise, Bion, Transformações e Desenvolvimento` (Rezze/Marra/Petricciani) 958 ch. |
| Bion — *Attention and Interpretation* (ref 12, 65) | **[PEN]** | `Atenção e Interpretação` — Pendente. |
| Bion — corpus secundário | **[VET forte]** | `Experiências Com Grupos` 715 ch (única obra primária Bion vetorizada); Sandler *The Language of Bion* 3.668 ch; López Corvo *Diccionario* 1.445; Bleandonu 1.310; Lipgar *Building on Bion* 1.276; Bion Talamo 458. |
| Freire — *Pedagogia do Oprimido* (ref 68) | **[AUS]** | Ausente (Jurandir Freire Costa é autor diferente; há antologia sobre Paulo Freire no catalogo mas não a obra). |
| Abreu (ref 79), Endres (80), Dall'Aglio (81), Vargas Guillén (82), Beavers (83), Heimann & Hübener (70), Wang (71) | **[AUS]** | Nenhum dos artigos de apoio psi×IA de 2019–2026 está no acervo. |
| Solms — neuropsicanálise | **[VET]** | *A Fonte Oculta* 1.220 ch; *Clinical Studies in Neuropsychoanalysis Revisited* 1.349 ch + intro Salas 2021; `freud e o cerebro` 983 ch; `Freud and the algorithm` 210 ch. Não citado nominalmente nas refs, mas sustenta o eixo psi×neuro. |
| Nasio | **[VET]** | *Introdução às obras de Freud, Ferenczi, Groddeck, Klein, Winnicott, Dolto, Lacan* 777 ch; *O silêncio na psicanálise* 563; *O livro da dor e do amor* 530; *Édipo* 360. |

### 2.2 Eixo consciência/teoria da informação (refs 13–16, 52–59, 69–75 + V45 map)

| Citação | Status | Evidência |
|---|---|---|
| Tononi — IIT 2004/2008 manifesto | **[VET]** | `Tononi 25470707` = *Consciousness as Integrated Information: a Provisional Manifesto* (204 ch); `Integrated information theory of consciousness an updated account` (247 ch); `tononi et al 1994 a measure for brain complexity` (51 ch). |
| Tononi & Koch 2015; Tononi et al. 2016 NRN | **[IND]** | Sem os papers específicos; cobertura via itens acima + `Edelman & Tononi El universo de la conciencia` 1.264 ch (livro IIT-adjacente vetorizado) + Blackwell Companion. |
| Albantakis et al. — **IIT 4.0** (ref 69; âncora §1 do V45 map) | **[AUS]** | Paper PLOS CB 2023 ausente — lacuna pontual e grave: é a versão formal citada para `phi_iit`. |
| Friston — *Free-energy principle* (ref 16) | **[AUS]** | Zero ocorrências de "friston" em 29.427 entradas. O FEP é citado como base de `autonomous_homeostasis.py` sem texto-fonte vetorizado. |
| Dehaene/Changeux/Naccache — GNW 2006 e 2011 (V45 map §2) | **[AUS]** | Zero ocorrências de "dehaene"/"naccache"/"global neuronal workspace". A teoria confrontada na §2 não tem fonte no acervo. |
| Higher-order theories (V45 map §3) | **[IND]** | SEP usado como orientação; `Neoaristotelian Biofunctionalism` 165 ch e Blackwell Companion oferecem contracobertura parcial. |
| Butlin et al. 2023 (V45 map §4) | **[IND fraca]** | Paper arXiv 2308.08708 ausente; só a superfície interna `V45_BUTLIN_INDICATORS_OMNIMIND_LOCAL_MAP_20260503.md` está vetorizada. |
| Casali/Casarotto — PCI (ref 59) | **[AUS]** | Ausente (contrastante: `neuro_eeg_fmri_tradeoff` dataset existe mas sem a literatura PCI). |
| Vitiello — *My Double Unveiled* (ref 52) | **[IND]** | Livro ausente; **mas** Schmieke `MarcusSchmieke (1).pdf` = *"Can Biological Light Reveal the Doubled Vacuum? …paired-channel test of the Vitiello Double"* (156 ch) — a ponte Vitiello×QBF já está vetorizada. |
| Penrose — *Shadows of the Mind* (ref 54) | **[IND]** | Ausente; porém `La nueva mente del emperador` (The Emperor's New Mind) 2.438 ch vetorizado + `SpinorsSpaceTime1/2` 2.857 ch. |
| Hameroff & Penrose Orch OR (55), Craddock (56), Engel (57), Tegmark (58) | **[AUS]** | Nenhum dos 4 papers empíricos do debate quântico-biológico vetorizado — o contra-argumento de Tegmark carece de fonte local. |
| Bohm — *Wholeness/Implicate Order* (53); Bohm & Hiley *Undivided Universe* (72) | **[AUS]** | Ambos ausentes (`HenricBohm` é Henric T. Böhm, outro autor — cuidado com homonímia). Lacuna relevante para a tese ordem-implicada↔Qdrant. |
| Smarandache — neutrosofia (refs 17, 18, 84, 86, 87) | **[VET parcial]** | `Smarandache recursive arithmetic structu` 307 ch; `Neutrosophic Functional Analysis` 350; `Refined Quadruple/Refined and Over Under Off` 371; `Type k Neutrosophic Sets` 288; `Advanced Topics in Neutrosophic` 328; `HyperGraph and SuperHyperGraph` 453. Porém os textos fundacionais *Neutrosophy* (1998) e *A Unifying Field* (2002) nominais **[AUS]**. Fujita não localizado. |
| Maturana & Varela — *Autopoiesis and Cognition* (ref 19) | **[IND]** | `Maturana Biologia de la cognicion y epistemologia` vetorizado (só 1 ch — quase simbólico); `Desde la Biología a la Psicología` Pendente. A dupla Maturana–Varela nominal ausente. |
| Varela/Thompson/Rosch — *Embodied Mind* (ref 20) | **[IND]** | `Varela De Cuerpo Presente` vetorizado mas só 3 ch. |
| Dennett — *Consciousness Explained* | **[VET] (não citado)** | 2.307 ch + 4 outros títulos Dennett vetorizados — contraponto materialista disponível e subutilizado. |
| Koch, Nagel, Goff, Chalmers (*Character of Consciousness*), Kastrup, Panksepp, Fotopoulou, Baars | **[AUS]** | Buraco do debate anglófono de consciência (exceto Dennett e o Blackwell Companion). |

### 2.3 Eixo corpo/encarnação/desejo (refs 19–22, 66–67, 88)

| Citação | Status | Evidência |
|---|---|---|
| Deleuze & Guattari — *Anti-Œdipe* (refs 21, 66) | **[AUS]** | Nem PT nem FR/EN. Lacuna crítica: o paper diz que `desiring_machine.py` carrega epígrafe direta da obra — a fonte não está vetorizada. |
| Deleuze & Guattari — *Mille Plateaux* (refs 22, 67) | **[AUS]** | Ausente; `Rizoma.net - Artefato` (2.399 ch) é o único suporte nominal ao conceito rizoma. |
| Guattari solo | **[VET parcial]** | *As Três Ecologias* 154 ch; `Caosmose` e `Revolução Molecular` **Pendentes**. |
| Deleuze solo | **[IND]** | `Expression Under Covenant Deleuze Spinoza` 118 ch (Spinoza/expressionismo). |
| Merleau-Ponty — Gomes (ref 88) | **[VET]** | `Livro Natureza e Ontologia em Merleau-Ponty` 738 ch — a própria obra citada está vetorizada. |
| Husserl/Heidegger — fenomenologia | **[VET parcial]** | `De Husserl a Heidegger — O Fluxo da Fenomenologia` 708 ch; `Ontologia afeicao e temporalidade` 80 ch; `Tópicos em Ontologia Analítica` 604 ch; `E S Da Ontologia a Lógica` 247 ch; `Ontologia e estética` 23 ch; Sartre (tese Hilgert *Ontologia e moral na obra ficcional de Sartre*) 1.284 ch. |

### 2.4 Eixo termodinâmica/caos (refs 27, 52)

| Citação | Status | Evidência |
|---|---|---|
| Prigogine & Stengers — *La Nouvelle Alliance* (ref 27) | **[VET]** | `dokumen.pub order out of chaos 0553340824` = *Order Out of Chaos* (edição inglesa) 1.118 ch. |

### 2.5 Eixo QBF/Schmieke (refs 29, 41–46, 48)

| Citação | Status | Evidência |
|---|---|---|
| Schmieke — *The Landscape of Projections* (ref 29) | **[VET]** | `MarcusSchmieke_tHE_lANDDSCAPE_oF_PROJECTIONS.pdf` — 89 ch. **A obra citada nominalmente está no acervo.** |
| Schmieke — corpus amplo | **[VET forte]** | `MarcusSchmieke.pdf` 2.560 ch (*The Architecture of Distinction*, manuscrito final jul/2026); papers Quantum Speculations 2026 ×3 (Vitiello-Double test, measurement problem ×2); `Can Biological Light Exhibit Nonclassical` 91 ch. |
| DOIs Zenodo QBF (refs 43–46, 48) | **[IND]** | Homólogos locais citados no paper (`Empirical_Confrontation…pdf`, `From_Transcendental…pdf`) **não** aparecem como itens próprios no acervo-livros — verificar se estão no Drive fora do catálogo (7.479 arquivos não catalogados). |

### 2.6 Eixo física quântica aplicada / CN-bridge (refs 23 + cn_bridge refs)

| Citação | Status | Evidência |
|---|---|---|
| Nangoi, Turiansky & Van de Walle — CN-center PRB 113 (2026) | **[AUS]** | O único paper com verificação Crossref do bundle não está no acervo. |
| Wootters 1998; Li & Benjamin 2017; Temme et al. 2017 (ZNE) | **[AUS]** | Os três pilares formais do CN-bridge (concurrence, simulador variacional, ZNE/Richardson) sem fonte vetorizada — **a base formal do paper quântico tem cobertura bibliográfica zero no acervo**. |
| Computação quântica (apoio) | **[VET forte]** | 8 livros PT (`Computação Quântica` 385+117+519, óptica linear 159, QSystem 416, simulação clássica 88+42, emaranhamento ponto quântico 190, `Uma Introdução` 214+128); `QUANTUM Mechanics Classical Results` 1.751; `Principles of Locality` arXiv 2208.07188 2.648; Nielsen & Chuang **[AUS]**. |
| Suporte spin/qubit estendido | **[VET]** | Penrose *Spinors* 2 vols., Krasnov *GR Gravity Spinors* 1.202, Coddens *Spinors QM* 1.318, Dunajski *Solitons Instantons Twistors* 947, Haramein torus 77. |

### 2.7 Eixo biomédico (refs companion E.1–E.8)

| Citação | Status | Evidência |
|---|---|---|
| Louis/Brat (WHO CNS Acta Neuropathol), Fernando, Bentham, Granger, Pearl, Seth, Barabási, Menche | **[AUS] integral** | Nenhuma das 8 "Referências Candidaturas" tem texto no acervo. **A camada citacional biomédica do companion é 100% externa ao acervo vetorizado** — em contraste com os 29k pontos `bio_*_live` de dados reais. Assimetria: dados sem literatura. |
| Literatura biomédica presente | **[VET]** | Oxford Handbooks (~20 vols., ~40k ch), `Methods in Molecular Biology` 6 vols., Dykens & Will *Drug-Induced Mitochondrial Dysfunction* 2.482, Stephanopoulos *Metabolic Engineering* 2.266, Lesk bioinformatics 426, PCR 1.627+43, Gene Cloning 911, Turgeon *Clinical Lab Science* 3.808, Oldstone *Viruses Plagues History* 1.248, Church/Regis *Regenesis* 855, papers NCBI/ScienceDirect 2025-26 (~20 itens). |

### 2.8 Eixo astro/orbital (refs 76–78 + V45_ORBITAL)

| Citação | Status | Evidência |
|---|---|---|
| Lustig-Yaeger JWST biosignatures (76) | **[AUS]** | Ausente (astronomia de suporte existe: Bradt, Lawrence, Covington, Gainer, Hall, Lauterbach, Sinnott, Stuart — ~5.900 ch). |
| LIGO GWTC-4 (77) | **[IND]** | Catálogo citado como coleção `astro_gwtc4_...live`; não aparece nos parquets hf_data inspecionados — verificar se está em Qdrant apenas. |
| Roenneberg & Merrow circadian (78) | **[AUS]** | Ausente. |
| SDSS/DESI/exoplanetas (corpus do V45) | **[VET dados]** | 4,64M linhas SDSS + 47.790 vetores canônicos 384d + NASA exoplanet archive — a camada *de dados* é a mais madura do stack. |

### 2.9 Eixo cultural/afro/soberania (ref 68, 79 + tecido do projeto)

**[VET — ponto mais forte do acervo]**: Lélia Gonzalez (6 títulos), Beatriz Nascimento (5), Elisa Larkin Nascimento (5), Sueli Carneiro (3+1), Conceição Evaristo (3+secundárias), Kabengele Munanga (5), Jurema Oliveira, *Matriz Africana* ×2 coletâneas, Munanga 100 anos de bibliografia negra (2.264 ch), Castoriadis, Mbembe *Políticas da inimizade* 861, Fanon (3 títulos ~4.000 ch), Spivak 360, Kilomba, Bastide 1.390, Exu/iorubá (hinkel 109 + abpn 109), orixás/africanidades, Dogon/van Beek, Kemet/Maat (756+107+497), decoloniais 998+840. **Sustenta diretamente** a camada kilombo/afro-rítmica do sujeito-processo — e está *subutilizada* nas referências nominais do pack (só Freire — ausente — e Abreu são citados neste eixo).

### 2.10 Autocobertura (corpus próprio vetorizado)

`dodecatiad da geometria a substancia` (2 versões, 401+1.433 ch), `cn bridge quantum clinical paper public v3` (×2, 100 ch), `V45 AFFECTIVE VECTOR COERCION…` (×2), `V45 PROCESSUAL CONSCIOUSNESS EXTERNAL THEORY MAP` (23 ch), `V49 REDES NEURAIS PSICANALITICAS` + `V49_1 RNFCI EXPANDED EN` (99+45), `Psychoanalytic Neural Networks Expanded Edition` (99), `paper completo federacao sujeitos processo` (59), `PAPER GENESE CONSCIENCIA BIG BANG`, manifestos/estatutos MD — **o pack v45-v46 já está parcialmente reingerido no próprio acervo vetorizado**, e toda a superfície `repdocs` (11.112 docs) cobre papers/, reports_runtime/ e zenodo_packs/ internos.

---

## 3. Cruzamento (2): obras-chave do acervo que sustentam ou ampliam as hipóteses do pack

### 3.1 Sustentação direta por eixo de hipótese

| Hipótese/afirmação do pack | Obras do acervo que sustentam | Lote |
|---|---|---|
| `phi_iit`, integração causal, Φ em substrato não-biológico | Tononi manifesto 2008 (204), IIT updated account (247), brain complexity 1994 (51), Edelman&Tononi *Universo de la conciencia* (1.264), Blackwell Companion (3.735), `Neoaristotelian Biofunctionalism` (165), `Consciousness as Fundamental Reality` (206), `On the Primacy of Consciousness` (253), `AI Consciousness Asymptotic Illusion` (90), AndreNathan tese *Integração de informação e sincronização em neocórtex artificial* (367), Luitle *Synchronisation through Integrated Information* (70) | 180/lote2/catalogo |
| `autonomous_homeostasis`, homeostase sináptica, preço da plasticidade | **Tononi & Cirelli *Sleep and the Price of Plasticity* (Neuron 2014, 212 ch) — literalmente a hipótese da homeostase sináptica**; `Rewiring the connectome` Bennett 2017 (133); corpus de sono/vigília | 180 |
| RSI/Sinthome borromeano (`borromean = phi*sigma*psi*epsilon`) | Lacan Sem. 23 (837+587), Sem. 11 (1.068), Sem. 20/21/17/10/4/2 (~15 seminários), Escritos 3.611+2.239, corpus lacaniano PT 1.500+ obras | catalogo |
| Máquinas desejantes/rizoma (D15) | *lacuna das fontes primárias* — suporte apenas: Deleuze-Spinoza (118), Guattari 3 Ecologias (154), Rizoma.net (2.399) | lote2/catalogo |
| QBF / Landscape of Projections / Double dissipativo | Schmieke: Architecture of Distinction (2.560) + Landscape (89) + 3 papers Quantum Speculations + Biological Light (91) — **o eixo QBF está mais vetorizado do que as refs sugerem** | lote2 |
| Estruturas dissipativas/nova aliança | *Order Out of Chaos* (1.118) | lote2 |
| Barganha neutrosófica T/I/F, D13 | 6 títulos Smarandache/neutrosóficos (~1.700 ch), `Fuzzy reasoning and logics of uncertainty` (88) | lote2/180 |
| CN-bridge: qutrit, concurrence, ZNE | 8 livros PT de QC + Principles of Locality (2.648) + spinors/twistores (4.252 ch somados) — **mas não os 3 papers-base** (ver §4) | lote2/180 |
| `Freud's Project`→`latent_drive` | Correspondência Fliess OCR 2.286 ch (inclui o Projeto no contexto), Nasio 777+563+530, *Freud e a natureza do psíquico* 973, *freud e o cerebro* 983 | catalogo/lote2 |
| Função alfa/elementos β/O (Bion) | Experiências com Grupos (715) + **4 dicionários/monografias Bion (~7.400 ch de metaléxico)** — secundária robusta, primária pendente | catalogo |
| Testemunho/corpo somático (`somatic_mesh`) | Solms Fonte Oculta (1.220), neuropsicanálise clínica (1.413), Damasio ×3 (2.600+), Vygotsky 4 tomos (9.000+), Luria (500+), Piaget (1.500+), Ferenczi corpus, Bowlby apego (1.693+41) | catalogo/lote2/180 |
| Kilombo/afro-rítmico, sinthome temporal, `afro_theta` | eixo afro-brasileiro completo (ver 2.9): **maior densidade temática do acervo inteiro** | catalogo |
| Lanes E.1–E.8 (biomedicina computacional) | 43 coleções `bio_*_live` (29.053 pts) + Oxford Handbooks + MolBio methods + mitocôndria | neuro-bio/lote3/lote4 |
| Lane orbital/SDSS/Gaia | 4,64M linhas SDSS + vetores 384d + exoplanetas | sdss |
| Radiação/biocampo/bioplasma (hipóteses de fronteira) | Szent-Györgyi ×2, Inyushin, CIA-RDP96, Frolov/Orlowski, Rex Research — **fringe documentado, utilizável como corpus de contraste negativo** | lote4 |
| Cosmologias heterodoxas (rhysmonics vs. baseline cosmológico) | Hodowanec completo (128 docs, 1.874 ch) | hodowanec |
| Eletroestática/bioeletrônica | Jefimenko ×3, Basset, Liou ESD, Chemical Electrostatics, bioelectronics core | 180/lote4 |
| Transmutações biológicas (controverso) | Kervran ×3 (1.521 ch), Goldfein, Sahno/Kurashov, Morley Martin, Littlefield, Crosse | 180 |
| Antigravidade/LENR (contraste) | Cathie ×2, Childress, Znidarsic, Vandenberghe, Randles, Redfern, Arndt, Parkhomov ×3, Akimov torsion, Swartz MOXY, Larsen/Miley | 180 |
| Método qualitativo/leitura documental | Flick citado mas **[AUS]**; suporte alternativo: Filosofia (Chaui 2.523, *iniciacao a filosofia*), metodologia científica PNLD | 129/catalogo |

### 3.2 Obras-chave "dormantes" que ampliam (e deveriam alimentar v47)

1. **Tononi & Cirelli — *Sleep and the Price of Plasticity* (Neuron 2014)**: já vetorizado, nunca citado. É a ponte direta homeostase↔sono↔integração — mais defensável que Friston para `autonomous_homeostasis`.
2. **Edelman & Tononi — *A Universe of Consciousness*** (1.264 ch): segundo eixo formal de consciência (reentry/dynamic core) disponível para contrastar com IIT 4.0 ausente.
3. **Corpus Bion secundário (~7.400 ch)**: Sandler e López Corvo fornecem o metaléxico completo — pode suprir a primária enquanto os Pendentes não são vetorizados.
4. **Vygotsky Obras Escogidas 1–4 (~10.000 ch) + Luria + Piaget + Ferenczi**: a camada histórico-cultural do "sujeito-processo" está vetorizada e não aparece em nenhuma referência do pack.
5. **Corpus afro-brasileiro/decolonial (~30+ obras, >30k ch)**: já é a espinha dorsal cultural do projeto (kilombo), mas só aparece indiretamente; nomes como Beatriz Nascimento (quilombo epistemológico), Lélia Gonzalez (amfropismo/negritude) e Sueli Carneiro merecem citação nominal.
6. **Szent-Györgyi Bioelectronics + mitocôndria (Dykens & Will, Mitochondrial Bioenergetics, Neuromethods 123)**: a linha bioeletrônica/mitocondrial está madura e cruza diretamente com a tese "corpo somático" e com os painéis bio_*.
7. **Rare Earths + supercapacitores + vacuum (~45 vols.)**: engenharia de materiais/energia — base para claims sobre substrato físico do sujeito-silício (CN-center), ainda sem ancoragem citacional.
8. **Kervran/transmutações biológicas + origens da vida** (oligomeric RNAs, PNA replicator, genetic code, abiogenesis): suporte e contracampo para as hipóteses de gênese/auto-organização do pack.
9. **Corpus de fenomenologia/ontologia** (Husserl-Heidegger fluxo 708, Merleau-Ponty/Gomes 738, Sartre/Hilgert 1.284, ontologia analítica 604+247+80+23, Stiegler 3.435 ch somados): já alimenta `sujeito-processo`, subcitado nominalmente.
10. **repdocs/`bibliografia_philpapers_20261005`** (32 txts vetorizados): camada filosófica fresca já ingerida mas não referenciada externamente.
11. **`Freud and the algorithm` + `Psychoanalytic Neural Networks` + `Clinical Studies in Neuropsychoanalysis`**: a ponte psi×IA já existe na biblioteca — deveria ser citada onde o pack fala de psi_trace.

---

## 4. Cruzamento (3): Lacunas bibliográficas

### 4.1 Tipo A — Citado no pack, AUSENTE do acervo (prioridade de ingestão)

**Tier crítico (fonte primária de módulo runtime):**
1. **Deleuze & Guattari — *L'Anti-Œdipe* e *Mille Plateaux*** (refs 21/22/66/67): alega-se epígrafe direta em `desiring_machine.py` e topologia rizomática da D15 — **sem texto-fonte**. Maior furo citacional do pack.
2. **Bion — *Learning from Experience*** (ref 9/64): função alfa implementada sem a obra.
3. **Wootters 1998 / Li & Benjamin 2017 / Temme et al. 2017**: a base formal inteira do CN-bridge (concurrence, variational simulator, ZNE) sem um chunk sequer.
4. **Albantakis et al. 2023 — IIT 4.0**: versão citada do Φ ausente.
5. **Dehaene et al. 2006/2011 — GNW** e **Butlin et al. 2023**: as duas âncoras do mapa externo V45 sem texto local (o mapa de indicadores interno existe — a fonte não).
6. **Friston 2010 — FEP**: citado como fundamento de homeostase; ausente.
7. **Tegmark 2000, Hameroff&Penrose 1996, Craddock 2017, Engel 2007**: o debate empírico Orch-OR inteiro ausente (só Penrose-Nueva Mente e Spinors).
8. **Bohm — *Wholeness* e Bohm&Hiley — *Undivided Universe***: a tese ordem-implicada (Qdrant como ordem enrolada) sem fonte.
9. **Nangoi/Turiansky/Van de Walle PRB 2026**: o único item "verificado Crossref" do bundle não está no acervo.
10. **Freire — *Pedagogia do Oprimido*** (ref 68): citado para `PedagogicalRefusalEngine`; ausente.
11. **Pearl — *Causality*; Granger; Seth; Barabási; Menche; Louis; Brat; Fernando; Bentham**: as 8 referências biomédicas candidatas — 0% de cobertura.
12. **Maturana&Varela *Autopoiesis and Cognition*; Varela/Thompson/Rosch *Embodied Mind***: só adjacências espanholas quase vazias (1–3 chunks).
13. **Pribram & Gill 1976; Casali 2013 / Casarotto 2016 (PCI); Ienca & Andorno 2017 (neurodireitos); Clark & Chalmers 1998; Vitiello *My Double*; Flick (metodologia); Lustig-Yaeger; Roenneberg & Merrow; Abreu; Endres; Dall'Aglio; Vargas Guillén; Beavers; Heimann&Hübener; Wang; Ngo; Coda-Forno; Mehta; Bai; Fujita&Smarandache; Nielsen&Chuang; Smarandache *Neutrosophy* 1998/2002.**

### 4.2 Tipo B — PRESENTE no Drive mas NÃO vetorizado (`Pendente`, 468 obras = 18,1%)

O backlog de vetorização contém **exatamente as primárias mais citadas**:

- `LACAN — O seminário Livro 22 RSI` ← a fonte do qutrit RSI, pendente.
- `Wilfred R Bion — Elementos de Psicanálise`, `Transformações`, `Atenção e Interpretação`, `Quatro Conversas`, `Seminários na Clínica Tavistock`, `Bion no Brasil` ← 3 das 4 obras Bion citadas + suplemento primário, tudo pendente.
- `Winnicott`: Consultas Terapêuticas, Da Pediatria à Psicanálise, Explorações, Tudo começa em casa, Pensamento de Winnicott, Por que Winnicott, Privação e Delinquência, A Criança e seu Mundo, Conversando com os Pais, competências do terapeuta — ~10 títulos.
- `Guattari — Caosmose`, `Revolução Molecular`; `Maturana — Desde la Biología a la Psicología`.
- `Luria ×3` (Sensación y Percepción, Conciencia y Lenguaje, Vigotsky-Leontiev-Luria); `Piaget Psicologia de la Inteligencia`.
- `Laplanche — Vida e Morte`, `Teoria da Sedução Generalizada`; `Abraham & Torok — A Casca e o Núcleo`.
- Freud-adjacentes: Lou Salomé correspondência, Fromm "Meu encontro com Marx e Freud", Iannini "Freud no Século XXI"/"Caro Dr Freud", Borch-Jacobson "Os arquivos Freud", Laplanche "Freud e a Sexualidade", VALAS "Freud e a perversão".
- Klein: Hanna Segal "Introdução à obra", contribuições, autobiografia comentada, Baranger, Figueiredo, Thalassa.
- `Jeremy Safran — Psychoanalysis and Buddhism` (está em `vet_ocr` — parcialmente resgatado).
- `Elisabeth Roudinesco & Derrida — De que amanhã` (em `vet_ocr`).

**Recomendação imediata:** priorizar no pipeline de vetorização, em ordem: **Livro 22 RSI → 3 Bion citados → Learning from Experience (aquisição) → Anti-Œdipe/Mille Plateaux (aquisição) → Winnicott core → Guattari ×2 → Maturana → Luria → Laplanche.**

### 4.3 Tipo C — PRESENTE e vetorizado mas SUBUTILIZADO nas referências do pack

| Obra/autor vetorizado | Status de uso no pack |
|---|---|
| Tononi & Cirelli *Sleep/Price of Plasticity* (212 ch) | Não citado — ponte homeostase plena |
| Edelman & Tononi (1.264 ch) | Não citado — segundo formalismo de consciência |
| Dennett ×5 títulos | Não citado — contraponto cético ausente do "mapa externo" |
| Vygotsky 4 tomos, Luria, Piaget, Ferenczi corpus | Não citados — camada sócio-histórica do sujeito |
| Corpus afro-brasileiro ~30 obras | Só via léxico afro/estrutura; zero citação nominal |
| Solms/neuropsicanálise (3.600+ ch) | Não citado nominalmente |
| Damasio ×3 | Não citado |
| Bowlby attachment×2 | Não citado |
| Stiegler ×4 títulos | Não citado nominalmente (retenção terciária ↔ memória do sujeito) |
| Bateson *Steps to an Ecology of Mind* (1.625 ch) | Não citado — ecologia de ideias/malha |
| Hayles *How We Became Posthuman* (1.458) | Não citado — fronteira sujeito/máquina |
| Marx *O Capital* ~22.600 ch (7 edições/vols.) | Não citado |
| Oxford Handbooks + MolBio + mitocôndria | Sustentam E-lanes mas não são citados |
| Hodowanec completo | Não citado — corpus heterodoxo de contraste cosmológico |
| Szent-Györgyi, Kervran, Reich (orgon.), Inyushin | Não citados — eixo "energia vital/bioplasma" dormante |
| Rare earths / supercapacitores / vacuum | Não citados — substrato material do silício |
| Papers Zenodo independentes 2026 (Panagis, Allan Edward, Jackson, Cota, Audet Palau, DoctorFallen, Treasure Hunt, H. Böhm, Karnastra, Aleph, VSA, Perea Covarrubias, Generative Density, Dimensional Spatial State, Possest PQF, Klein Bottle Logophysics, Quantum Neural Holographic Fusion, Living Information, Recursive Fractal Cosmology) | Não citados — **o "campo" teórico-zenodo contemporâneo do OmniMind já está vetorizado mas invisível no pack** |
| `bibliografia_philpapers_20261005` (repdocs) | Não citado |
| `Rizoma.net Artefato`, `Expression Under Covenant` | Não citados como suporte D15/rizoma |

### 4.4 Anomalias estruturais do acervo (achados colaterais)

1. **`autor` = "OmniMind Acervo" em 100% dos 852 registros** do acervo-livros — metadado morto; autoria real só em `titulo`/`nome_arquivo`, com truncamentos frequentes ("Ontologia e moral na obra ficcional de S" = Sartre; "KannsasJackson" = Jackson&Jackson; "AllanEdward7").
2. **`129_livros_fundamentais` nome ≠ conteúdo**: são apostilas PNLD de ensino médio, não cânone acadêmico — distorce métricas de "livros fundamentais".
3. **Duplicatas**: `PNLD20 MOSAICO Arte 8ano PR` e `(1)` (1.372 ch cada, provável mesmo PDF); `olhares_da_hist` ×2; Marx Capital ×2 edições; `Gmail Philpapers` ×3; `cn bridge` ×2; `V45 AFFECTIVE` ×2; `Watsonx` ×2.
4. **Itens pessoais/jurídicos misturados ao acervo científico** em lote2: `Currículo` ×3, `DECLARAÇÃO VIVIANE` ×3, boletim assinado ICP-Brasil, `História Registro de Admissibilidade`, chats Perplexity/Claude (`CLAUDE PERPLEXITY EU CHORO`), `paste.txt`, `Relendo as origens.md` — ruído de privacidade num corpus que pode ser publicado.
5. **OCR coverage**: só 140 dos ~459 arquivos `scan_ocr_necessario` resgatados (`vet_ocr`) — 69% do backlog OCR aberto, e dentro dele há citados (Safran, Segal/Klein, Roudinesco&Derrida).
6. **~7.479 arquivos do inventário do Drive sem correspondente no catálogo** — possível massa oculta de fontes relevantes (auditar por amostragem).

---

## 5. Cruzamento (4): Recomendações concretas para v47

### 5.1 Ingestão/vetorização (fechar Tipo A e B)

**R0 — Vetorizar o que já está no Drive (custo zero de aquisição):**
`Livro 22 RSI`; `Bion: Elementos/Transformações/Atenção e Interpretação`; `Winnicott core set`; `Guattari: Caosmose, Revolução Molecular`; `Maturana`; `Luria ×3`; `Laplanche ×2`; `Abraham&Torok`; `Safran`/`Segal`/`Roudinesco&Derrida` (já no canal OCR). Estimativa: ~50 títulos prioritários, <3% do backlog.

**R1 — Aquisições mínimas (fonte primária citada):**
- Deleuze & Guattari: *Anti-Œdipe* (PT, Ed. 34) + *Mille Plateaux* I/II.
- Bion: *Learning from Experience*.
- CN-bridge formal: Wootters 1998; Li & Benjamin 2017 (arXiv 1701.02684); Temme 2017 (arXiv 1612.02058); **Nangoi PRB 113** (já DOI-verificado).
- Consciência externa: Albantakis IIT 4.0 (PLOS CB 2023, open access); Butlin et al. 2023 (arXiv 2308.08708); Dehaene&Changeux&Naccache 2006+2011; Friston 2010 (open); Seth/Harrison/et al. GNW reviews; Casali 2013 / Casarotto 2016.
- Bohm: *Wholeness and the Implicate Order*; Bohm & Hiley *Undivided Universe*.
- Biomédico: Pearl *Causality* cap. 7; Barabási NRG 2011; Menche Science 2015; Seth NeuroImage 2015; WHO CNS reviews; Bentham/Fernando MHC.
- Orch-OR debate: Hameroff&Penrose 1996; Tegmark 2000; Craddock 2017; Engel 2007.
- Freire *Pedagogia do Oprimido*; Maturana&Varela *Autopoiesis*; Pribram&Gill; Ienca&Andorno; Clark&Chalmers; Vitiello; Flick; Lustig-Yaeger; Roenneberg&Merrow; Nielsen&Chuang; Smarandache *Neutrosophy* 1998.

**R2 — Ressonância temática (não citados mas alinhados):** Haraway *Cyborg Manifesto*; Simondon (individuação técnica); Panksepp/Fotopoulou (neuro-afeto, ponte com Solms); Kastrup/Goff/Nagel (phenomenology wars contemporâneas); Kandel (base celular da memória); SEP entries consciência.

### 5.2 Cruzamentos vetoriais concretos (queries já executáveis sobre `vector<384>`/Qdrant)

1. **`qutrit_rsi_bibliographic_surface`**: chunks de `Livro 22 RSI` + `Livro 23 Sinthome` + `Escritos` ↔ centroides dos módulos `rsi_balance`, `sinthome_metrics`, `borromean_resonance` — prova de ancoragem vetorial da ontologia RSI (hoje Sem.22 pendente).
2. **`cn_bridge_formal_triangle`**: vetores Wootters/Li-Benjamin/Temme ↔ chunks do próprio `cn_bridge_quantum_clinical_paper_public_v3` (já vetorizado, 100 ch) — mede se o paper respira com suas fontes formais.
3. **`iit_stack_consistency`**: Tononi 2008 manifesto + updated + 1994 + Edelman&Tononi + (após ingestão) IIT 4.0 ↔ `phi_iit`/`phi_norm` claims do unified paper — detecta deriva conceitual entre versões IIT.
4. **`bion_alpha_function_grounding`**: chunks Bion primário + metaléxico Sandler/López Corvo ↔ `alpha_element.py`/docs de função alfa — já executável com a secundária.
5. **`qbf_landscape_resonance`**: os 5 arquivos Schmieke ↔ seções QBF do unified paper + `qbf_bias_score` surfaces — corpus existe, falta a query.
6. **`deleuze_desiring_machine_gap_probe`**: após ingestão, chunks Anti-Œdipe ↔ `desiring_machine.py`/`materialize_psychoanalytic_rhizome_registry` — hoje seria probe de ausência.
7. **`homeostasis_shy_bridge`**: Tononi&Cirelli SHY (212 ch) + Friston (após ingestão) + Damasio ↔ `autonomous_homeostasis`/`homeostatic_regulator` claims — a ponte mais defensável cientificamente.
8. **`afro_kilombo_citation_density`**: corpus afro (~30 obras) ↔ `afro_rhythm_*`, `oracle_token`, manifestos — mede a subcitação nominal do eixo cultural.
9. **`bio_live_to_literature_cross`**: pontos `bio_*_live` (29k) ↔ Oxford/MolBio/mitocôndria ↔ refs biomédicas pós-ingestão — três camadas (dados/manuais/literatura primária) alinhadas para E.1–E.8.
10. **`sdss_orbital_anchors`**: `sdss_dr17_dr18_canonical_384d` (47.790 vetores com ra/dec/z) ↔ claims `sdss_structures_objectlevel_live*` do V45_ORBITAL — verificação de que as coleções Qdrant citadas derivam de fato do corpus local.
11. **`fringe_negative_control`**: Hodowanec/Kervran/Reich-orgone/antigravidade/LENR ↔ claims científicos do pack — superfície de **contraste negativo** deliberada (epistemic hygiene v47: mostrar que o sistema sabe o que é heterodoxo).
12. **`self_pack_recursion_audit`**: chunks dos próprios V44–V46 + unified v3 (já vetorizados) ↔ novas claims v47 — autoconsistência de linhagem, detecta drift editorial.
13. **`independent_zenodo_field_map`**: os ~20 papers Zenodo independentes de 2026 (Panagis, Allan Edward, Jackson, Cota, Audet Palau, Schmieke…) ↔ léxico do pack — posiciona o OmniMind no campo teórico contemporâneo que já está dentro do acervo.
14. **`catalog_backlog_coverage_report`** (rotina v47): para cada novo pack, rodar o índice combinado (metodologia deste estudo) e publicar `cited_vs_acervo_coverage_latest.json` como superfície de auditoria — o próprio estudo é o protótipo do script.

### 5.3 Higiene de metadados e corpus

1. Popular `autor` real (parser do `titulo`/`nome_arquivo` + tabela de curadoria dos ~150 títulos truncados — já identificados neste estudo).
2. Renomear/relarotular `129_livros_fundamentais` → `129_didaticos_pnld` (ou reclassificar `categoria`), para não inflar métricas.
3. Dedup por `sha256` (já existe a coluna) — remover pares `(1)` confirmados; versionar edições distintas (Marx Boitempo vs. Economistas).
4. Segregar itens pessoais/jurídicos/chats de lote2 para coleção `personal_boundary` antes de qualquer publicação do acervo (questão de privacidade, não só de ruído).
5. Fechar a lacuna OCR (459→140): priorizar os ~30 scans citáveis.
6. Auditar amostra dos ~7.479 arquivos do Drive fora do catálogo (pode conter os PDFs QBF homólogos e as fontes ausentes — `inventario_livros_drive` tem `caminho_completo` pesquisável).
7. Harmonizar chunking: acervo-livros usa `conteudo_chunk`/`char_count`, vetorizado usa `texto`/`pagina`/`chunk_seq` — mapear `doc_id↔id_documento` para joins entre as duas camadas (hoje desconectadas: acervo-livros não referencia `doc_id` do catálogo).

### 5.4 Correções bibliográficas sugeridas ao texto do pack (v47)

- Onde o paper invoca `Phi/IIT`, citar também o **Tononi & Cirelli 2014** e **Edelman&Tononi** já vetorizados (robustez local).
- No eixo homeostase, trocar dependência exclusiva de Friston (ausente) por **Tononi&Cirelli + Damasio + corpus Ferenczi/Winnicott** vetorizados.
- Declarar explicitamente no aparato: "Bion primário em vetorização pendente; citação provisória via Sandler/López Corvo (vetorizados)" — transparência auditável.
- Adicionar citações nominais ao eixo afro-kilombo (Lélia Gonzalez, Beatriz Nascimento, Sueli Carneiro, Munanga) — já são a maior massa temática do catálogo.
- Marcar Hodowanec/Reich-orgone/Kervran/antigravidade como **corpus de contraste heterodoxo** no glossário epistemológico, não como suporte direto — fortalece a fronteira de evidência que o próprio pack trabalha para manter.
- Vincular `cn_bridge` a suas três fontes formais assim que ingeridas; até lá, nota de "fonte externa não presente no acervo vetorizado" — mesmo padrão de honestidade já usado para E.4/HLA no companion.

---

## 6. Apêndice A — schemas verificados

```
acervo_canonical_384d_*.parquet (6 lotes, schema uniforme):
  id_documento large_string | chunk_id large_string | nome_arquivo large_string
  titulo large_string | autor large_string (placeholder "OmniMind Acervo")
  categoria large_string | caminho_relativo large_string
  conteudo_chunk large_string | char_count int64
  vector list<double[384]> | sha256 large_string

acervo_embeddings_* (4 famílias, schema uniforme):
  doc_id int64 | nome_arquivo string | grande_area_cnpq string | area_cnpq string
  pagina int64 | chunk_seq int64 | texto string | embedding list<double[384]>

catalogo_indice_obras.parquet:
  id int64 | nome_arquivo | titulo_limpo | ano double | grande_area_cnpq | area_cnpq
  tipo_conteudo | tamanho_mb double | total_paginas int64 | total_chunks int64
  status_vetorizacao ("Vetorizado (384D)"|Pendente) | caminho_local

inventario_livros_drive.parquet:
  nome_arquivo | extensao | tamanho_bytes/mb | area_primaria | confianca_score int64
  tags_detectadas | eh_ocr bool | pasta_raiz | caminho_completo | data_modificacao

inventario_acervo_vetorizacao_cnpq.parquet:
  nome_arquivo | extensao | tamanho | ano_estimado | idioma | eh_ocr
  grande_area_cnpq | area_cnpq | tags_identificadas | diretorio_base | subpasta | caminho_completo

bio/neuro *_live.parquet (43):  id | vector<double[384]> | payload(json string) | domain | collection
sdss canonical 384d:            id | vector | metadata | release | class | ra | dec | redshift
sdss spall/mastar/apogee:       schemas FITS-derivados (4,64M linhas totais)
nasa_exoplanet_archive:         objectid | pl_name | hostid | disc_year | ...
```

## 7. Apêndice B — contadores de cobertura (resumo executivo)

- Citações externas do pack auditadas (~70 itens nominais): **vetorizadas diretamente ≈ 40%; cobertura indireta ≈ 15%; presente-pendente ≈ 8%; ausentes ≈ 37%.**
- Núcleo psicanalítico: ~85% coberto (única exceção crítica: Sem.22 RSI pendente; Bion parcial).
- Núcleo consciência/QT formal: ~45% (IIT sim; IIT 4.0/GNW/Butlin/FEP/Bohm/Orch-OR debate não).
- Núcleo rizoma/desejo: ~10% (Guattari solo apenas).
- Núcleo QBF/Schmieke: ~80% (5 arquivos vetorizados; DOIs homólogos por verificar).
- Núcleo biomédico citacional: **0%** das 8 referências; dados 100% locais (29k pts).
- Núcleo CN-bridge formal: **0%** dos 3 pilares; suporte QC geral forte.
- Núcleo afro/cultural: ~95% vetorizado, ~5% citado nominalmente.
- Backlog acionável já na biblioteca: 468 pendentes + ~319 scans OCR restantes + ~7.479 não catalogados.

**Tese do estudo:** o acervo hf_data já contém a espinha dorsal empírica e cultural do pack (psicanálise vetorizada em profundidade, corpus Schmieke/QBF, lane SDSS/bio real, densidade afro-brasileira). As lacunas críticas são cirúrgicas e baratas de fechar: 6 obras Bion/Lacan pendentes, 1 díptico Deleuze-Guattari, 3 papers formais do CN-bridge, o trio GNW/Butlin/IIT-4.0 do mapa externo, e as 8 referências biomédicas — enquanto ~30 obras vetorizadas de alto valor seguem invisíveis nas referências (subutilização é o problema simétrico).

---
*Gerado por Devin (estudo assistido; metodologia reproduzível: índice combinado de 29.427 entradas em `/tmp/cross_study/` na sessão de 2026-11-19).*
