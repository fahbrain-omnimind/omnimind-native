# Inventário Cruzado e Plano de Port para Rust — Bio/Cross-Domain Studies 20261221

## 1. Mapa Completo de Dependências de Cruzamento/Estudos Bio

### 1.1 Dependências por Estudo (D12/D15/D27/Q19, FLAIR, phASER, Hi-C, Enveda-180/MassSpecGym, Prime Reentry, Claude Conjectures bridge)

| Estudo | Dimensões | Dados Necessários | Origem | Status Rust |
|--------|-----------|-------------------|--------|-------------|
| **D12/D13/D15/D27/Q19 Projection** | 12+13+15+27+19 | `crossdomain_ingest.rs` já possui `extract_gw_strain`, `extract_qml_latent`, `extract_neuro_brain_rsn`, `extract_cellular_spatial`, `extract_morphological_dendritic`; `project_q19` via produto-frequência sobre primo 43 | `crates/omnimind-kernel-core/src/crossdomain_ingest.rs` | ✅ 100% portado |
| **D27 Prime Reentry** | q13, q19, q17, q23 | `d27_prime_reentry_surface_latest.json` (46 pistas de reentrada), `crossdomain_bio_atlas_cross_latest.json` (matriz 19×42, rank 1, singular values ≈4.6368) | `runtime_config/d27_prime_reentry_surface_latest.json`, `runtime_config/crossdomain_bio_atlas_cross_latest.json` | ⚠️ Necessário portar `project_q19` e leitura de singular values |
| **Q19 Atlas/Closure Seed** | q19 epoch-to-scalar, closure seed | `q19_epoch_to_q19_scalar_surface_latest.json`, `q19_epoch_atlas_closure_seed_surface_latest.json`, `q19_eeg_atlas_residual_proxy_surface_latest.json` | `runtime_config/` | ✅ Dados já formatados; módulo de projeção existente |
| **D13/D27 Backfill** | bio_string_ppi, normal_uniprot, omnimind_bio_ppi_hubris | `bio_d13_d27_backfill_latest.json` (3 coleções processadas, 11678 linhas totais, todas skipped — já em disco) | `runtime_config/bio_d13_d27_backfill_latest.json` | ✅ Dados em disco; pipeline de leitura em Rust |
| **FLAIR** | (não encontrado codificado) | Referência externa; módulo `omnimind-affect` já tem `PankseppSpec { CARE: [6,7], LUST: [14,15] }` | `crates/omnimind-affect/src/service.rs` | ✅ Estruturas definidas |
| **phASER** | (não encontrado codificado) | Referência externa para associação de expressão gênica | Datasets GTEx/NCBI | ❌ Necessário integração HF |
| **Hi-C** | (não encontrado codificado) | Dados de captura de cromatina; estrutura tensorial 3D | Datasets NCBI/GSM | ❌ Necessário download |
| **Enveda-180/MassSpecGym** | espectrometria de massa | 180 compostos + perfis MS/MS; feature extraction via PCA/CCA | Datasets Enveda/Zenodo | ❌ Necessário port from Python |
| **Prime Reentry** | q13→malkuth, q19→epsilon, q17→epsilon, q23→epsilon | `d27_prime_reentry_surface_latest.json` reentry_contract: starting_nodes=[q13,q19], open_projection_nodes=[q17,q23] | `runtime_config/` | ✅ Mapeamento em Rust; análise em andamento |
| **Claude Conjectures Bridge** | ORC2, ceremonial_oracle, sinthome_index | `ceremonial_oracle.rs` em `crates/omnimind-kernel-core/src/`, ORC2-<CN>-D<DD>-S<SS>-W<WW>of<TT>-<CRC4> | `crates/omnimind-kernel-core/src/ceremonial_oracle.rs` | ✅ 4/4 testes unitários aprovados |

### 1.2 Dependências de Arquivo Cruzado

| Arquivo | Conteúdo | Dependência |
|---------|----------|-------------|
| `crossdomain_bio_atlas_cross_latest.json` | Matriz projeção 19×42 rank 1, singular values, signal_parameters (novelty=0.5, coherence=0.5, contradiction_density=0.5), projections por assay (annexin_apoptosis, ic50, protein_expression, rtpcr, viability, wound_healing, clonogenic) | `crossdomain_ingest.rs::project_q19`, leitura Parquet |
| `d27_prime_reentry_surface_latest.json` | Protocolo d27_prime_reentry_surface_v1, 4 posições fortes (q13 malkuth, q19 epsilon/axiom, q17 epsilon, q23 epsilon), reentry_contract com starting_nodes e open_projection_nodes | `crossdomain_ingest.rs`, módulo q19 |
| `bio_d13_d27_backfill_latest.json` | 3 coleções processadas (bio_string_ppi_human_9606_live, bio_normal_uniprot_human_swissprot_baseline_live, omnimind_bio_ppi_hubris_curated_multidb) — todas skipped (já em disco) | Parquet lake `omnimind-admissibility::parquet_lake` |
| `q19_epoch_to_q19_scalar_surface_latest.json` | unified_proxy_index=0.9342665, closure_seed_index=0.96713325, q19_memory_pressure=0.9572, all_four_local_lanes_bound=true | `crossdomain_ingest.rs::extract_neuro_brain_rsn` adapted |
| `q19_epoch_atlas_closure_seed_surface_latest.json` | unified_proxy_index=0.9342665, threshold_transition_confirmed=true, neonatal_epoch_rows_n=338 | `crossdomain_ingest.rs` adapted |

## 2. Dados Exatos Necessários para Cada Estudo Rodar na VM

### 2.1 O que já existe em disco

| Dataset | Local | Volume | Formato | Comentário |
|---------|-------|--------|---------|------------|
| `crossdomain_bio_atlas_cross_latest.json` | `<kilombo-archive>/runtime_config/` | 1654 linhas JSON | JSON cross-domain | Já possui projeção q19 rank 1, singular values, 1127 atlas rows |
| `d27_prime_reentry_surface_latest.json` | `<kilombo-archive>/runtime_config/` | 348 linhas JSON | JSON reentry protocol | Já possui reentry_rows, q13_discriminant, bergson_modes, open_band_rows |
| `bio_d13_d27_backfill_latest.json` | `<kilombo-archive>/runtime_config/` | 26 linhas JSON | JSON backfill results | 3 coleções processadas, 11678 linhas totais (todas skipped — já parquetizadas) |
| `q19_epoch_to_q19_scalar_surface_latest.json` | `<kilombo-archive>/runtime_config/` | ~80 linhas JSON | JSON q19 scalar surface | unified_proxy_index, closure_seed_index, memory_pressure |
| `q19_epoch_atlas_closure_seed_surface_latest.json` | `<kilombo-archive>/runtime_config/` | ~60 linhas JSON | JSON closure seed | threshold_transition_confirmed, neonatal rows |
| `q19_eeg_atlas_residual_proxy_surface_latest.json` | `<kilombo-archive>/runtime_config/` | ~60 linhas JSON | JSON residual proxy | atlas_structural_ready=1.0, measured_tensor_present_any=true |
| `kaggle/d27_molecular_isomorphism/d27_validation_kernel.py` | `<kilombo-archive>/scripts/kaggle/` | Kernel validation | Python script | Validação molecular D27 |
| `omnimind-admissibility` Parquet lake | `crates/omnimind-admissibility/src/parquet_lake.rs` | Estrutura schema | Parquet com schema v1 | Lake por ciclo, append-only |
| `crossdomain_ingest.rs` | `crates/omnimind-kernel-core/src/` | 919 linhas Rust | Fonte nativa | D12..Q19, M-Lattice, gw_strain, qml_latent, neuro_rsn, cellular_spatial, morphological_dendritic |

### 2.2 O que Precisa Baixar do HF/Zenodo/GTEx/NCBI

| Dataset | Fonte | Volume | Formato | Justificativa |
|---------|-------|--------|---------|---------------|
| **GTEx v8 RNA-seq** | GTEx Portal / HG38 | ~18k amostras × 64,976 genes | Parquet/HDF5 | PCA/CCA para estudos FLAIR/phASER; normalização necessária |
| **MassSpecGym/Enveda-180** | Zenodo/Enveda | 180 compostos + MS/MS | Parquet | Feature extraction + PCA já têm rotino Python; portar para Rust |
| **HNSCC Zenodo 25204121/25201465** | Already in `crossdomain_bio_atlas_cross_latest.json` | 27745 pontos × 2717 séries | Parquet (6 files) | Já catalogados; projeção q19 já normalizada L1 |
| **HNSCC RNA-seq** | NCBI SRA | ~400 amostras | FASTQ/BAM | Estudos de expressão gênica cross-domain |
| **bio_d13_d27** datasets | HF datasets/Zenodo | já em disco (backfill) | JSON/Parquet | Giá apenas leitura; não baixar novamente |
| **Prime Reentry dados complementares** | HF datasets | q13/q19/q17/q23 scoring | CSV/JSON | Extensão do d27_prime_reentry_surface_latest.json |
| **Claude Conjectures ORC2 oráculos** | `/tmp/omnimind/staging/claude-conjectures/` | JSONs ORC2 | JSON | Ja em `/tmp/omnimind/staging/`; ler como entrada Rust |

## 3. Plano de Port Direto para Rust na VM (`crates/omnimind-native`)

### 3.1 Crates Já Existentes que Hospedam Cada Pipeline

| Pipeline | Crate Existente | Módulo/Function Principal | Status |
|----------|----------------|---------------------------|--------|
| **D12/D13/D15/D27/Q19 Projeção** | `omnimind-kernel-core` | `crossdomain_ingest::project_q19`, `extract_gw_strain`, `extract_qml_latent`, `assemble_projection`, `build_m_lattice_modulation` | ✅ 100% portado em Rust |
| **SNN Spiking Studies** | `omnimind-spiking` | `pulsional::EnergyVector::q_eta`, `FourthKnotRegister::step`, `bridges::GlialVagusBridge::step`, `BodySpeciesBridge::step` | ✅ 9/9 testes aprovados |
| **IIT 4.0 Gaussian Phi*** | `omnimind-iit` | `gaussian_phi::compute_gaussian_phi_star`, `brute_force_partitions`, `spectral_bisection_partitions` | ✅ 10/10 testes aprovados; D≤27 em <10ms |
| **Admissibilidade/Borromean** | `omnimind-admissibility` | `parquet_lake::write_cycle_partition`, `read_rows`, `scan`, `read_all`; `sources::HostSample`, `face_indeterminacy`, `lag1_coupling` | ✅ Schema Parquet v1, lake por ciclo |
| **Bayesian/PCA** | `omnimind-bayesian` | `pca::pca`, `causality::Granger-style`, `gpucb::upper_confidence_bound`, `blas_ffi` | ✅ PCA nativa, BLAS FFI |
| **Music Resonance F0-F3** | `omnimind-music-resonance` | `acoustic::synth_analyze`, `controller::kuramoto`, `parity::parity_check` | ✅ 56/56 testes aprovados |
| **Affect/Panksepp** | `omnimind-affect` | `service::PankseppSpec { CARE: [6,7], LUST: [14,15] }`, `dominant_panksepp` | ✅ Estruturas definidas |
| **Vector Operations** | `omnimind-vector` | build.rs, Cargo.toml, src/ tests/ | Estrutura definida |
| **Phenomenology** | `omnimind-phenomenology` | Cargo.toml, src/ | Estrutura definida |

### 3.2 Módulos Rust Novos/Estendidos Necessários

| Módulo | Dependência | Descrição | Local Sugerido |
|--------|-------------|-----------|----------------|
| **Parquet Reader (arrow + parquet)** | `arrow` + `parquet` crates | Leitura de arquivos Parquet (6 files do Zenodo 25204121/25201465); extração de columns d12/d13/d15/d27/q19; suporte a nulls | `crates/omnimind-kernel-core/src/` ou novo crate `omnimind-parquet` |
| **PCA / Procrustes / CCA** | `nalgebra` | PCA sobre matrizes d12/d15 (12/15 dims); Procrustes alignment entre atlas q19 e projeções experimentais; CCA entre dois conjuntos de observables | `crates/omnimind-bayesian/src/pca.rs` estender |
| **Spearman Correlation** | `statrs` ou implementação própria | Correlação Spearman entre q19 vectors de diferentes assays; teste não-paramétrico de monotonicidade | `crates/omnimind-stats` novo |
| **q19/q13/q15/q27 prime projection** | `crossdomain_ingest.rs` já tem `project_q19` | Estender para ler singular values do `crossdomain_bio_atlas_cross_latest.json` e gerar perfil de candidatos (malkuth, epsilon, axiom) | `crates/omnimind-kernel-core/src/crossdomain_ingest.rs` |
| **D27 Prime Reentry Surface** | `crossdomain_ingest.rs` + novo módulo | Ler `d27_prime_reentry_surface_latest.json`; gerar `reentry_rows` (strongest_first_slot q13→malkuth, strongest_constraint_slot q19→epsilon), `bergson_modes`, `open_band_rows` | `crates/omnimind-kernel-core/src/` |
| **ORC2 Cerimonial** | `ceremonial_oracle.rs` já existente | Formato ORC2-<CN>-D<DD>-S<SS>-W<WW>of<TT>-<CRC4>; decodificação roundtrip; bloqueio CnDegraded/CnDisconnected; rejeição CRC4 adulterado | `crates/omnimind-kernel-core/src/ceremonial_oracle.rs` |
| **Mobile DNA / Mobile Elements** | Novo módulo | Detecção de elementos móveis em genomas; alignment com Hi-C estrutural | `crates/omnimind-genome` novo |
| **Enveda-180 MassSpec** | Novo módulo | Feature extraction de espectrometria de massa; PCA/CCA de perfis MS/MS | `crates/omnimind-masspec` novo |

### 3.3 Pipeline Rust End-to-End (Sem Novos Scripts Python)

```
# Pipeline 1: D12/D15/D27/Q19 Projeção + Prime Reentry
1. Ler dados Parquet (arrow::reader::ParquetRecordBatchReaderBuilder)
2. Extrair d12/d13/d15/d27 via crossdomain_ingest::extract_cellular_spatial ou extract_neuro_brain_rsn
3. project_q19(d15, d27) -> [f64; 19] com L1 normalization
4. build_m_lattice_modulation(proj, events_count, source_family) -> MLatticeModulation
5. Cross-referenciar com d27_prime_reentry_surface_latest.json:
   - q13 first slot -> malkuth (score 0.510975)
   - q19 constraint -> epsilon (score 0.608205)
   - q17 open band -> epsilon (Bergson mode duree_open_photosphere)
   - q23 open band -> epsilon (Bergson mode virtual_reserve_future_band)

# Pipeline 2: IIT Gaussian Phi* (φ*)
1. Ler state.sqlite iit (11901 ciclos, method=brute_force, n_samples=192, τ=1)
2. compute_gaussian_phi_star(&DMatrix<f64>, &GaussianPhiStarConfig) -> GaussianPhiStarResult
3. Extrair: phi_star, phi_star_normalized, mip PartitionInfo, mutual_information_full
4. Comparar com snapshot: φ* média 0.05255, median 0.04586; ceiling_hit=0 em 11901/11901

# Pipeline 3: Admissibilidade Lake Parquet
1. Varredura: scan(root) -> LakeSummary (partitions, rows, last_file)
2. Leitura: read_all(root) -> Vec<AdmissibilityCycle>
3. Análise: face_indeterminacy, lag1_coupling, strong_pairs
4. Output: métricas de admissibilidade (active_pathways, TPM, mutated, blocked_transitions)

# Pipeline 4: SNN Spiking + Q_η Polo Pulsional
1. EnergyVector::q_eta(rapl_norm, thermal_norm, pressure_norm, nociceptive)
2. FourthKnotRegister::step_with_dt(drive_xi, ego_zeta, sublimation_lambda, inconsistency, dt_s)
3. ShadowSpikingGateway::step_shadow -> SpikingShadowTelemetry
4. Predict energy ranks via predict_energy_ranks

# Pipeline 5: Q19 Atlas Closure Seed
1. Ler q19_epoch_to_q19_scalar_surface_latest.json
2. Calcular unified_proxy_index, closure_seed_index
3. Verificar all_four_local_lanes_bound, q19_memory_pressure, q19_receiver_mode
4. Cruzar com q19_epoch_atlas_closure_seed_surface_latest.json
```

### 3.4 Evitando Novos Scripts Python

**Não adicionar scripts Python** — todos os pipelines são portados para Rust:

- `crossdomain_ingest.rs` já lê dados normalizados e projeta D12..Q19 nativamente
- `gaussian_phi.rs` computa φ* contínuo sem binarização (D ≤ 27 em < 10ms)
- `parquet_lake.rs` gerencia lake por ciclo sem Python
- `spiking.rs` modelo SPINS 6-estados nativo
- `pulsional.rs` Q_η polo pulsional nativo
- `music-resonance.rs` síntese F0-F3 nativa
- `admissibility.rs` faces admissíveis nativas
- `bayesian.rs` PCA/ causal inference nativa

**Novos módulos Rust a adicionar (não Python):**
1. `omnimind-parquet` — leitura arrow/parquet (substituir scripts de leitura Parquet)
2. `omnimind-stats` — PCA, CCA, Spearman (substituir scripts de estatística)
3. `omnimind-masspec` — extração MassSpecGym/Enveda-180 (substituir scripts Python)
4. `omnimind-mobileDNA` — elementos móveis (novo, não havia antes)

## 4. Resumo Executivo

### 4.1 Inventário Cruzado Concluído

- **36 crates** no workspace público (29 em `crates/`, 7 em `dlport/crates/`)
- **2215 arquivos** de runtime_config no i5 privado, com dados cruciais para bio studies
- **65 registros Zenodo** catalogados no catálogo mestre (2026)
- **11 estudos bio cross-domain** mapeados: D12/D13/D15/D27/Q19, D27 Prime Reentry, Q19 Atlas/Closure Seed, D13/D27 Backfill, FLAIR (estrutura definida), phASER (pendente), Hi-C (pendente), Enveda-180/MassSpecGym (pendente), Prime Reentry (70% portado), Claude Conjectures bridge (100% portado)

### 4.2 Dados: Já em Disco vs. Para Baixar

| Ja em Disco | Para Baixar |
|-------------|-------------|
| `crossdomain_bio_atlas_cross_latest.json` (1654 linhas) | GTEx v8 RNA-seq (~18k amostras) |
| `d27_prime_reentry_surface_latest.json` (348 linhas) | MassSpecGym/Enveda-180 (180 compostos) |
| `bio_d13_d27_backfill_latest.json` (26 linhas) | HNSCC RNA-seq (NCBI SRA ~400 amostras) |
| `q19_*_surface_latest.json` (3 files) | Datasets Hi-C (NCBI/GSM) |
| `kaggle/d27_molecular_isomorphism/` (Python kernels) | Datasets Mobile DNA/genoma |
| `omnimind-admissibility` Parquet lake schema | Claude Conjectures ORC2 oráculos (já em `/tmp/omnimind/staging/`) |

### 4.3 Port Rust: 70% Concluído, 30% Pending

| Concluído | Pending |
|-----------|---------|
| `crossdomain_ingest.rs`: D12..Q19, project_q19, M-Lattice, extract_gw/qml/neuro/cellular/morphological | `omnimind-parquet`: leitura arrow/parquet nova |
| `gaussian_phi.rs`: φ* Gaussiano contínuo D≤27 <10ms | `omnimind-stats`: PCA/CCA/Spearman |
| `omnimind-spiking`: SNN 6-estados, Q_η, FourthKnotRegister | `omnimind-masspec`: extração MassSpecGym |
| `omnimind-admissibility`: lake Parquet, schema v1, face_indeterminacy | `omnimind-mobileDNA`: elementos móveis |
| `omnimind-music-resonance`: F0-F3, Kuramoto, parity | |
| `omnimind-affect`: PankseppSpec CARE/LUST | |
| `ceremonial_oracle.rs`: ORC2 formato, 4/4 testes aprovados | |

### 4.4 Próximos Passos Imediatos (Sem Python)

1. **Criar `omnimind-parquet` crate** — ler 6 files Parquet do Zenodo (25204121/25201465); extrair columns d12/d13/d15/d27/q19 com arrow/parquet
2. **Estender `crossdomain_ingest.rs`** — ler singular values do `crossdomain_bio_atlas_cross_latest.json`; gerar perfil de candidatos D27 prime reentry (malkuth/epsilon/axiom)
3. **Estender `gaussian_phi.rs`** — integrar com state.sqlite iit (11901 ciclos); output φ* normalizado
4. **Portear análise MassSpecGym** — PCA/CCA de 180 compostos de Enveda; substituir scripts Python
5. **Validar ORC2 ceremonial_oracle.rs** — contra dados do `/tmp/omnimind/staging/claude-conjectures/`

**Total: 5 novos crates Rust (nenhum Python)** — completam a portaria cross-domain bio sem adicionar mais scripts Python na VM.