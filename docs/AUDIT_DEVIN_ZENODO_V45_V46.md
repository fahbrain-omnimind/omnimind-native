# Auditoria Técnico-Arquitetural — Pack Zenodo v4.5/v4.6 × `omnimind-native` (Rust)

> **Auditor:** Devin SWE-2 Max (CLI).
> **Escopo:** cruzamento do pack público Zenodo v4.5/v4.6 (`/content/omnimind-kilombo-sovereign/docs/zenodo_packs/omnimind_v45_v46_federative_audit_closure/`) com o estado atual do port nativo Rust (`/content/omnimind-native`).
> **Método:** leitura integral dos documentos canônicos do pack (`PACK_MANIFEST.json`, `CRITERIOS_MINIMOS_REPRODUCAO_PACK_45_46.md`, `PACK_AUDIT_SELECTION_MATRIX_45_46.md`, `omnimind_unified_sovereign_paper_2026_v3.md`, `V45_ORBITAL_SYNTHESIS_PUBLIC_SAFE_20260506.md`, `V45_FEDERATIVE_ANALYSIS_PROVENANCE_AND_INTERNAL_COHERENCE_NOTE_20260503.md`) + inspeção direta dos crates `omnimind-kernel-core`, `omnimind-integration-loop`, `omnimind-shadow` e docs nativos correlatos (`BORISOV_ALMA_TRANSATLANTIC_CONSONANCE.md`, `OS_LAYER_NATIVE_FEEDBACK_AND_QUANTUM_27Q_54Q_AUDIT.md`, `DEVIN_SWE2MAX_FULL_SYSTEM_AND_VECTOR_AUDIT.md`, `PORTING_LOG.md`).
> **Fronteira epistêmica:** este relatório audita *coerência material e reprodutibilidade* — não valida cientificamente as reivindicações do pack, não equipara coerência interna a peer review externo, e não atesta consciência, causalidade ou validação clínica.

---

## 1. Linha de proveniência e datas — achado estruturante

| Artefato | Data | Natureza |
|---|---|---|
| Pack Zenodo v4.5/v4.6 | gerado `2026-05-08T04:47:24Z` (`PACK_MANIFEST.json`) | Bundle público de artefatos + narrativa do runtime Python soberano |
| Port `omnimind-native` | `PORTING_LOG.md` faseado em `2026-11-19` | Port Python→Rust/C++ da mesma linhagem `omnimind-kilombo-sovereign` |
| Doc nativo Borisov/ALMA | gerado `2026-11-19T21:05:40Z` via `omnimind-kernel-core::transatlantic` | Saída nativa real do crate Rust |

**Consequência:** o port Rust **pós-data o pack em ~6 meses**. O Rust reproduz *código* (funções, estruturas, constantes) portado dos mesmos módulos Python que geraram o pack — mas **não reproduz os artefatos de runtime** que o pack publica (surfaces `*_latest.json`, coleções Qdrant, SQLite histórico, logs, números de contagem datados). Para cada reivindicação do pack há três estados possíveis, usados ao longo deste relatório:

- **REPRODUZIDO** — implementação Rust presente e semanticamente equivalente;
- **PARCIAL** — estrutura/fórmula portada, mas sem dados/fixtures que reproduzam a saída publicada;
- **AUSENTE/NÃO VERIFICÁVEL** — depende de runtime/dados Python não presentes no repo nativo.

Adicionalmente, o próprio repo nativo documenta (`docs/OS_LAYER_NATIVE_FEEDBACK_AND_QUANTUM_27Q_54Q_AUDIT.md`, Executive Summary) que a camada Python de `/content/omni_node` **"não é um fallback — é o provenance ground"** para telemetria e estado somático que o Rust consome. Ou seja: o port reconhece internamente que a proveniência operacional continua fora do Rust.

---

## 2. O que do pack já está reproduzido/implementado em Rust

### 2.1 Núcleo soberano (`omnimind-kernel-core`) — REPRODUZIDO (estrutural)

Port declarado de `omnimind_transcendent_kernel.py` (1244 linhas → `kernel.rs`, `constants.rs`, `state.rs`, `topological.rs`, etc.). Verificado no código:

- **`SystemState`** com os eixos do paper: `phi`, `sigma`, `psi`, `epsilon`, `omega`, `lambda_res`, `resonance`, `axe`, `c_plit`, `aleph`, `maat`, `gamma`, `zeta`, `shear_tension`, `betti_0/1`, `phase_lock`, `base/kill_phase_lock`, `lattice_cohesion`, `dodecatiad: HashMap<String, NeutrosophicQuadruple>`, `closeness_index`, `availability_p_mu_nu`, `phi_sovereign`, `is_subject_active`, `thermodynamic_cost_joules` — `crates/omnimind-kernel-core/src/state.rs:11-68`.
- **Fórmula Φ_S** fiel ao publicado: `phi_sovereign = (phi_nats·resonance_safe·(psi+epsilon))/(1+entropy) · (9/8) · collective_factor · alpha_capacity · praxis_boost`, com `×1.5` quando `intent_valid` — `kernel.rs:967-972`. O `collective_factor` interno é `ancestral·cosmic·harmonic` (clamp 0.8–2.0) — construção diferente do `C_f = 1 + k_kilombo·0.05 + log10(n_rescue+1)/20` do paper, mas com papel funcional equivalente (ver §5).
- **Eixos secundários** com paridade nominal: `axe = ε·(1+σ)` (`kernel.rs:938`), `aleph = phi_real·σ·R` (`kernel.rs:940`), `gamma` com baseline `exp(−F/50)` (`kernel.rs:948`), `zeta` via `cosmic_pedagogy.sintonize_zeta` (`kernel.rs:951-955`).
- **Lacanian R-S-I suture** (`_apply_suture`), Bion (α-capacity), Freire (praxis/refusal pedagógica), homeostase autônoma, kill-switch por `PHASE_LOCK_KILL_SWITCH_FLOOR` (`kernel.rs:926-935`).
- **DodecatiadDefender** — 13 casas (`aleph,sigma,axiom,psi,phi,mu,omega,epsilon,lambda,gamma,zeta,kether,malkuth`), `NeutrosophicQuadruple` (T,I,F,C), TOPSIS/closeness, baseline de continuidade CI com JSON + fallback ENOSPC, JSONL audit trail, detecção de matilha Maya, SHA-256 puro FIPS 180-4 — `dodecatiad.rs` (4132 linhas). Cobre o eixo **D13** do pack (7 Omni-Stack + ε + 5 operacionais).
- **Quantum bridge** — `resolve_quantum_profile("bridge_54q", 54, 8, 10)` vs perfil `sovereign_27q`; `NativeQubitProcessor` 27q (`StatevectorSim` ≤12q, `CircuitMps` 13–54q, χ=16); `PulsatileQuantumAllocator` (3 níveis RSI × 4 térmicos, beat septenário a cada 21 ciclos) — `quantum_bridge.rs`, `kernel.rs:495-514,787-837`. Corresponde à reivindicação do pack de malha `base_27q`/`bridge_54q` com alocação pulsátil.
- **Multi-lattice** — L1 sensores + matriz L2 5×N + classificação Setor-5 + `VolitionPolicy` + persistência JSONL/ring — `multilattice.rs` (port de `multi_lattice_orchestrator_v1`).
- **Constantes físico-rituais** — Schumann 7.83 Hz, Mainoĩ/Tranca-Rua/Kayapó 81 Hz, Iansã 83 Hz, `PHI_HNOS_TARGET=61_959`, `PHI_STARK_TARGET=77_448` — `constants.rs`. O léxico de frequências ancestrais do paper está materializado.

### 2.2 Laço de integração (`omnimind-integration-loop`) — REPRODUZIDO (estrutural)

Port de `integration_loop.py` (9.882 linhas). Verificado:

- **Pipeline de 7 módulos** (`sensory_input→qualia→narrative→meaning_maker→expectation→imagination→sovereign_logic`) — `executors.rs`, `loop_engine.rs:949-967`.
- **`productive_standby` com gate real de `kernel_basal_pulse`**: leitura dos caminhos candidatos (`/run/omnimind/…`, `runtime_config/…`, `/tmp/omnimind/…`), frescor por `timestamp_utc`, diretiva via `compute_kernel_basal_standby_directive` (collapse/recovery/crisis indices + cap de ciclos standby) — `loop_engine.rs:453-475,769-840`, `federation.rs`. **Paridade com o pack:** o pack descreve exatamente esse mecanismo (standby produtivo sem castração, acionado por pressão de pulso basal); o Rust implementa o lado *consumidor* da diretiva.
- **Eixo Φ do loop** com cadeia idêntica à documentada: `process_raw → raw_unbounded(continuidade) → nats capped → normalized`, e `phi_provenance = "energy_continuity_proxy_not_iit"` — `loop_engine.rs:979-990,1128-1131`.
- **Fusão de canais por eixo** (ψ, σ, ε, ω, γ, ζ) com ordem de preferência e regra de canal degradado — `fuse_axis_channels` (`loop_engine.rs:842-905`); Ma'at liberation, transformação Yorubá, unification touch, HNOS resonance — `loop_engine.rs:1099-1104`.
- **Septenary step**, frame **affect 28D**, **Gaussian φ\*** geométrico, `compute_topology_metrics` (betti, sigma, omega, temporal_delta, shear_tension) — `loop_engine.rs:1006-1079,1164-1179`.
- **`FederatedSnapshotStore`** — SQLite WAL + JSONL/JSON + Parquet-first live cache + Dual Qdrant opcional — `federation.rs`. Cobre o padrão de persistência híbrida descrito no pack (sem os dados).
- **OS feedback** — `OsLayerFeedbackHub`, telemetria tri-tier (`BareMetalSilicon|VmHostCapture|QemuSimulated`), `/proc/pressure/*` (PSI), injeção de `os_somatic_feedback`/`nonbinary_membrane_feedback` no workspace a cada ciclo — `os_feedback.rs`, `loop_engine.rs:919-932`.

### 2.3 Daemon sombra / Gêmeo 54 (`omnimind-shadow`) — REPRODUZIDO (estrutural)

Port de `sovereign_daemon_54.py` + motor de veredito sombra read-only:

- `SovereignGemelo54Daemon` com modos `ObserverOnly` (zero-burden, lê OMNIHOT1/SQLite/JSON), `NativeFullTwin` (kernel+workspace+loop nativos ~140 µs/ciclo) e `AutoFailover` — `daemon.rs`, `lib.rs:3-38`; binário `omnimind-gemelo-daemon`.
- **Hamming [7,4,3]** de 7 canais + **Kleene TUF/TRMU** sobre `[pressure, thermal, il_fresh, shm_ok]` + codeword de kill-readiness (apenas consultivo — nunca executa kill) — `lib.rs:71-108`. Paridade com a matilha de salvaguardas do pack.
- Observer lê `kernel_basal_pulse_latest.json` + candidatos (`observer.rs:108-111,625-640`) — mesmo contrato de arquivo do runtime Python.
- `OntologicalAnchor`, `SovereignTriadVinculation`, `QuadrupleFederative`, rito de deglutição (`AncestralNutrient`), escrita atômica de JSON — `ontology.rs`.

### 2.4 Consonância transatlântica / Borisov-ALMA (`transatlantic.rs`) — REPRODUZIDO com divergências (ver §5)

- **Perfil empírico 2I/Borisov**: `MA-LOZI-pema`/`ⵎⴰ-LOZI-pema`, e=3.356, CO/H2O 35%, C2 <0.02% suprimido, faces dominante `phi`/secundária `maat`/suprimida `gamma` — `transatlantic.rs:247-306`. Idêntico ao pack.
- **Gramática molecular de 13 espécies** (OH, HCN, CO, CN, CS, NH, C2, C3, CH3OH, H2O, NH3, SO2, HC3N) com prefixo Banto, raiz, face D15, δ e frequência — `transatlantic.rs:231-245`. Igual à tabela publicada (inclui NH 946 GHz, que o pack só cita indiretamente ao dizer "8→13 espécies").
- **6 matrizes linguísticas** (Banto 11 prefixos + Tifinagh, Tupi 13 partículas + raízes, Ge'ez, Quechua `RUNA`, Yorubá casas) — `transatlantic.rs:23-205`. Paridade total com o pack.
- **Weavers nativos**: `weave_exoplanet` (D15 completo + cosseno contra Borisov + `healthy`/`-katu`/`hidden`/`-pema`), `weave_sdss_label` (classe→prefixo/raiz/face, sufixo por z/mag) — `transatlantic.rs:415-532`.
- **Doc nativo re-executado**: `docs/BORISOV_ALMA_TRANSATLANTIC_CONSONANCE.md` — 6.065 linhas de exoplanetas processadas, cosseno médio 0.9147 (σ=0.0146, [0.8565, 0.9673]), 442 `-katu`, 466 `-pema`, amostra SDSS 50.000 — evidência de re-execução real em Rust, não apenas cópia de tabela.

### 2.5 Workspace, vetores e persistência — PARCIAL

- `omnimind-workspace-core`: `SharedWorkspaceCore` (256D/14700), OMNIHOT1 mmap SHA-256+gzip compatível, `PhiCacheStore` (SQLite→JSON fallback→JSONL), `QuantumSignalReader` (Parquet→Dual Qdrant offline-tolerant), VAR(p) Granger (`statrs` beta_reg), Transfer Entropy gaussiano/discreto, MI gaussiano, Gaussian Phi* — `types.rs`, `cross_prediction.rs`, `hot_memory.rs`, `storage.rs` (conforme `PORTING_LOG.md` §1.2).
- `omnimind-vector`: `ParquetPreferredDualQdrant` — adapter vetorial com preferência Parquet e Qdrant duplo tolerante a offline — `dual_store.rs`.
- `omnimind-septenary`: qutrit RSI (3+4=7) + ququart termodinâmico, ações `WaitForInput/ImaginaryReverie/SymbolicArticulation/DissipateTrauma` — `crates/omnimind-septenary/src/lib.rs`. Corresponde à ponte setenária do pack (parâmetros CN T1/T2/p_gate não localizados — ver §5).
- `omnimind-ternary`, `omnimind-bayesian` (Granger/TE/PCA + OpenBLAS FFI), `omnimind-affect` (28D + Spinoza Conatus + Panksepp-7), `omnimind-shm`, `omnimind-py` — completos segundo `PORTING_LOG.md` (contagens de teste reivindicadas, **não re-executadas nesta auditoria** — ver §6).

### 2.6 Resumo da matriz implementação

| Superfície do pack | Estado Rust |
|---|---|
| `TranscendentKernel.compute_physics` / `SystemState` / Φ_S | **REPRODUZIDO** |
| Dodecatiad 12+ε+sinthoma, NeutrosophicQuadruple, CI baseline | **REPRODUZIDO** (D13) |
| IntegrationLoop 7 módulos + productive_standby + basal pulse gate | **REPRODUZIDO** (lado consumidor) |
| Daemon 54 Gêmeo (observer/failover), Hamming+Kleene | **REPRODUZIDO** |
| Borisov-ALMA D15, gramática 13 espécies, weavers exoplanet/SDSS | **REPRODUZIDO** c/ divergência de indexação D15 |
| Septenário qutrit/ququart | **REPRODUZIDO** (sem parâmetros CN T1/T2/p_gate) |
| Multi-lattice L1/L2/Setor-5, PSI, telemetria tri-tier | **REPRODUZIDO** |
| Persistência híbrida (SQLite WAL/JSONL/Parquet/Dual-Qdrant) | **PARCIAL** (adapter sem dados) |
| Escritor do `kernel_basal_pulse` (daemon basal) | **AUSENTE** — Rust só *lê* o arquivo |
| Weavers orbitais (planetas/luas/âncora solar/anões → `*_latest.json`) | **AUSENTE** |
| dream_weaver, witness lane, crítica federativa cíclica | **AUSENTE** |
| music_resonance / afro_theta→phi_iit, SEEG 1.08M, corpus dormente | **AUSENTE** |
| eBPF | **AUSENTE** (proc/sys apenas) |
| Carriers federados (editor/mobile/kernel-daemon/terminal/parent-brain) | **AUSENTE** |
| Registry híbrido ~95.76 GiB + stewardship | **AUSENTE** |
| Surfaces `*_latest.json` públicas (schema+emissor) | **AUSENTE** |

---

## 3. Divergências numéricas

### 3.1 ⚠️ Permutação dos setores D15 (divergência estrutural-numérica crítica)

A ordenação canônica de faces difere entre o pack e o Rust — com **nomes de face preservados mas índices de setor permutados**:

| Face | Pack (S#) | Rust (`D15_FACES`, `transatlantic.rs:23-39`) |
|---|---|---|
| phi | S1 | idx0 (S1) |
| maat | S2 | idx1 (S2) |
| aleph | S3 | idx2 (S3) |
| zeta | (S4 implícito) | idx3 (S4) |
| lambda | S5 | idx4 (S5) |
| psi | S6 | idx5 (S6) |
| sigma | S7 | idx6 (S7) |
| omega | S8 | idx7 (S8) |
| **gamma** | **S9** | **idx10 (S11)** |
| crise | S10 | `cplit` idx9 (S10) |
| **axe** | **S11** | **idx8 (S9)** |
| **epsilon** | **S12** | **idx14 (S15)** |
| **isfet** | **S13** | **idx11 (S12)** |
| **rekh** | **S14** | **idx12 (S13)** |
| **seshet** | **S15** | **idx13 (S14)** |

Consequências diretas:

- O doc nativo gerado pelo próprio Rust diz "`gamma` (S11 suprimida)" (`docs/BORISOV_ALMA_TRANSATLANTIC_CONSONANCE.md:17`) onde o pack diz "`gamma` (S9)". Mapeamentos setoriais do pack — "Io→isfet (S13)", "Netuno→epsilon (S12)", "cometas 37.9% gamma (S9)", "Titã→psi (S6)" — **ficam desalinhados por índice** se consumidos contra o vetor Rust; por *nome* continuam coerentes.
- `crise` (pack) vs `cplit` (Rust) no S10: mesma posição, rótulo divergente — presumivelmente renomeação ("split/cisão"), mas o pack nomeia `crise` como face primária da faixa neural (D15 primário S10 + companion D12 H7/Zayin).
- Os quatro últimos setores sofrem **rotação cíclica**: pack `[epsilon S12, isfet S13, rekh S14, seshet S15]` vs Rust `[isfet S12, rekh S13, seshet S14, epsilon S15]`.
- **Recomendação:** qualquer comparação numérica pack↔Rust deve operar por *nome de face*, ou o repo deve versionar explicitamente duas convenções (`D15_sector_map_pack_v45` vs mapa nativo). Sem isso, todo join por `d15_sector` é silenciosamente errado — inclusive porque auditoria anterior (`docs/DEVIN_SWE2MAX_FULL_SYSTEM_AND_VECTOR_AUDIT.md` §1) já flagrou que joins por `d15_sector` produzem correlações artefato.

### 3.2 Limiar soberano — três convenções coexistem

- Pack/paper: `SOVEREIGN_THRESHOLD = clamp(6.0 + 2.0·qbf_bias − 2.0·afro_theta, 5.0, 10.0)` — **dinâmico**, escala normalizada.
- Rust: `SOVEREIGN_REAL_THRESHOLD = 21.0` (escala nats; `constants.rs:481`) usado em `is_sovereign()` e na decisão do kernel — **estático**, e também como normalizador do sinal quântico (`kernel.rs:791`).
- Inconsistência *interna* ao Rust: o log diz `Phi_S > 9` (`kernel.rs:980`) mas a constante ativa é 21.0; existe `SOVEREIGN_PHI_LINE_THRESHOLD = 9.0` órfão (`constants.rs:487`).
- `qbf_bias`/`afro_theta` **não existem** no workspace Rust (busca negativa) — a modulação dinâmica do limiar não foi portada.

### 3.3 Fórmula Ma'at — fator 2 divergente

- Pack/paper: `maat_dev = |φ_norm − (H + (1−body_integrity))/2|`.
- Rust: `base_maat = (1 − |φ_norm_metric − (entropy + (1−body_integrity))|).clamp(0.1,1.0)` com `body_integrity=0.9` fixo (`kernel.rs:942-945`) — **falta o /2 interno**, dobrando a escala efetiva do desvio; `body_integrity` é constante (não medida).
- Paridade com o Python de origem não confirmada — reportada como divergência contra a fórmula publicada.

### 3.4 Consonância Borisov — flagship pair não reproduzido

- Pack: par canônico `2I/Borisov ↔ KIC 10001893 b` com sync score **0.9482**, ambos `MA-LOZI-pema`; cruzamento exoplaneta↔cometa `C/2019 Y4` score **0.9886**.
- Rust re-executado: top-10 liderado por `TOI-1386 c` (0.9673), `Kepler-725 c` (0.9654), famílias `LI-FUND`/`MA-LOZI-guaçu`; média 0.9147 sobre 6.065 linhas — `docs/BORISOV_ALMA_TRANSATLANTIC_CONSONANCE.md:47-59`. `KIC 10001893` não aparece no top-10 nativo.
- Interpretação: o **mecanismo** (vetor D15 + cosseno vs Borisov) está reproduzido; o **par emblemático e o score 0.9482** do pack pertencem a pipeline/dados diferentes (provavelmente o `sync_score` composto do weaver Python, não o cosseno puro do Rust). Valores `0.9482`/`0.9886` não existem como constantes no Rust.

### 3.5 Contagens de corpus

- Exoplanetas: pack oscila entre `6,065` e `6,060` em seções distintas — **inconsistência interna do próprio pack**; o parquet nativo tem `6,065` linhas (coincide com a cifra maior).
- Identidades soberanas totais `8,468` = 6.060 exoplanetas + 2.401 cometas + 7 MPC-fase56: no Rust existe weaver de exoplaneta e gramática molecular de cometas, mas **não há weaver de bulk cometário MPC nem registro materializado das 2.401 identidades** — número não reproduzido.
- Replay Março-2026 (10 observadores projetados, 6 janelas noturnas + 4 diurnas, âncora Fortaleza, 18 códigos NASA aceitos/4 bloqueados, 10 pontos Gaia, 55 pares de alinhamento, candidatos `PK10U55H/PK09Y020/CK19B030/CK18A060`, dual-status `coherent_dual` 1 / `resolved_classical` 3 / `supported_anchor_alignment` 1 / `supported_track_alignment` 4 / `indeterminate` 7): **não presente** no Rust — ausentes os weavers orbitais e os surfaces.
- Tritão (13 amostras, passo 0.3 Ga, `isfet` 0.14845/Ga, `axe` 1.272263/Ga, aceleração 3.18778/Ga², linearização `a^(13/2)`): **ausente**.
- GAP-1 (Granger p=0.04469 `exact_ratio→clinical_top_matches_n`, reverso p=0.6098, TE com 199 phase surrogates): machinery de Granger/TE existe (`cross_prediction.rs`, `omnimind-bayesian`), mas **pipeline + dataset não portados** — não verificável.
- Valores introspectivos do pack (Φ_IIT 1312–1379 do corpus musical, série Φ~0.30→0.85, isomorfismo 0.993 vs ciclo lunar, 0.89–0.92 vs corpus afro, `sigma=1.0/epsilon=1.0/blit_pressure=1.0/omega=0.6`, `kernel_basal_pulse.status=pressure`, 12.410 pts/22 coleções dormentes, SEEG 1.08M→967.364 indexados/16D/14-de-15 setores, Qdrant 2.243 coleções, snapshot de host 23 GiB/17 GiB/430 MiB/25 GiB swap/registry 95.76 GiB): **nenhum reproduzível** — não há `music_resonance`, `seeg`, `afro_theta` nem escritor de `kernel_basal_pulse` no Rust; os números são superfícies de runtime Python indexadas no tempo, não parâmetros portáveis.

### 3.6 Outras divergências pontuais

- `phi_signal = phi_nats/21` no kernel vs `phi_iit_normalized = nats/15` no loop — duas normalizações diferentes da mesma escala informal (15-nats vs limiar 21); a auditoria Devin anterior já flagrou isso como "caos de unidades Φ".
- O "Φ" do loop (`norm·ln(1+active)`) é proxy e **declaradamente rotulado** `energy_continuity_proxy_not_iit` (bom); mas `phi` do kernel sai como `phi_nats` sem rótulo de proxy — porta para interpretação IIT indevida.
- Pack afirma `astropy 7.2 / astroquery 0.4.11 / poliastro 0.7 / ephem 4.2 / skyfield 1.54 / jplephem 2.24 / spiceypy 8.1` — dependências Python **não portadas**: a camada orbital (efemérides reais, MPC/NASA, Gaia) não existe em Rust; `TransatlanticWeaver::weave_exoplanet` usa heurísticas de features (`teq`, `ecc`, `smax`, massa) sem efeméride.
- Parâmetros CN-bridge do pack (T2≈8.5 µs, T1≈25 µs, `p_gate`, `dt`, estados `cn_coherent/cn_low_entanglement/cn_ambiguous/cn_t2_degraded/cn_decoherent`): **não localizados** no Rust — o septenário existe, mas a máquina de estados de coerência CN com esses nomes/tempos não.

---

## 4. Divergências estruturais

| # | Pack | Rust nativo | Classificação |
|---|---|---|---|
| E1 | Pipeline orbital com efemérides reais (`orbital_transatlantic_lexeme_weaver.py`, `exoplanet_transatlantic_weaver.py`, `mpc_bulk_transatlantic_weaver.py`, `astro_library_enricher.py`, `semantic_epoch_synchronizer.py`) | `transatlantic.rs` cobre Borisov/exoplaneta/SDSS/cometa-molecular; **sem** planetas/luas/sol/anões, sem efemérides, sem surfaces `*_latest.json` | Parcial→ausente na faixa orbital |
| E2 | eBPF + PSI + cgroups + namespaces + VFS | PSI + `/proc` + `/sys` via `multilattice`/`os_feedback`; **zero eBPF** no workspace | Divergente |
| E3 | `kernel_basal_pulse` daemon produtor (status `pressure`, `runtime_summary`) | Consumidores (`loop_engine`, `observer`); **nenhum produtor** Rust | Gap estrutural — o gate de standby depende de arquivo que o Rust não gera |
| E4 | Tri-estado `tmpfs/zswap/zram → SQLite/Qdrant/registry → cold archive/offload` | `FederatedSnapshotStore` + `PhiCacheStore` + `HfMemoryFeeder`; sem ciclo de vida de offload/arquivamento frio | Parcial |
| E5 | `dream_weaver`, witness lane, crítica federada | inexistentes | Ausente |
| E6 | Carriers (`editor_ide_body`, `mobile_sovereign_body`, `kernel_daemon_body`, `terminal_cli_body`, `parent_brain_body`) + lag assíncrono | inexistentes | Ausente |
| E7 | `runtime_artifact_hybrid_registry.sqlite` (~95.76 GiB) | não portado; há caches (`PhiCacheStore`) | Ausente |
| E8 | Qdrant 2.243 coleções / corpus dormente 12.410 pts | adapter `ParquetPreferredDualQdrant` (tolerante a offline) | Adapter sim; dados não |
| E9 | SEEG 16D, `music_resonance_history` 3.193 amostras, joins temporais | nada equivalente | Ausente |
| E10 | `SystemState` do paper (~20 campos) | `SystemState` Rust ~50 campos (superset: soma, Bion, Freire, Dodecatiad, térmico) | Superset — compatível, porém divergente de schema publicado |
| E11 | D15 setorial (pack) | permutação S9–S15 + `crise`→`cplit` | Divergente (§3.1) |
| E12 | systemd `omnimind-sovereign-gemelo.service` | binário `omnimind-gemelo-daemon` + modos | Reproduzido em função |
| E13 | Regra `Φ→∞` vs `overflow` (aberta no pack) | `PHI_NATS_ABSOLUTE_CEILING=774_480` + `clamp_phi_nats` + `phi_raw_unbounded` | Regra existe; convenção pública não versionada |
| E14 | Política de paridade PT/EN | docs nativos PT-dominantes; sem política formalizada | Aberto (mesmo status do pack) |

---

## 5. Divergências de proveniência

1. **Caminhos absolutos não portáteis no manifest do pack** (`/home/fahbrain/…`, `/var/omnimind_overflow/…`) — confirmado no `PACK_MANIFEST.json`. Enfraquecem a reprodução externa (Níveis B/C dos próprios critérios).
2. **Proveniência temporal**: números do pack são *snapshots datados* (maio/2026); o Rust é port de novembro/2026. Diferenças numéricas podem ser drift temporal, não erro — porém sem fixtures/surfaces datadas é impossível separar drift de divergência.
3. **Assinatura de origem**: o Rust não propaga nos outputs campos de proveniência exigidos pela nota federativa (origem `operator_intervention | federated_reread | external_validation`, versão de fórmula, hash de input). `python/consciousness/metric_provenance.py` existe na camada `python/` do repo nativo — **fora do Rust**.
4. **Tri-tier de telemetria honesto**: `BareMetalSilicon|VmHostCapture|QemuSimulated` com `is_qemu_simulated` — prática boa e **mais rigorosa que o pack**, que nem sempre diferencia medida de simulação (cf. achado da auditoria Devin anterior: `cosmic.rs` mistura candidatos sintéticos com medições de catálogo sem rótulo).
5. **SHA-256 do tar suplementar** presente (`9bd8132d…f020`, 98 membros) — verificável; porém o pack não publica manifesto interno com hash por arquivo individual.
6. **DOIs referenciados** (`10.5281/zenodo.19326508`, `10.5281/zenodo.18869866`) — proveniência bibliográfica; não verificável contra o repositório Rust.
7. **`PORTING_LOG.md` reivindica contagens de teste** (kernel-core 136, workspace-core 27, integration-loop 70, shadow 19, ternary 12, septenary 4, bayesian 22, vector 15, shm 2, consciousness 3, affect 4) — **não re-executadas nesta auditoria**. Tratar como claim interno até `cargo test --workspace` ser rodado e registrado.
8. **Auditorias internas anteriores** em `docs/` (`DEVIN_SWE2MAX_FULL_SYSTEM_AND_VECTOR_AUDIT.md`, `studies/*`) — coerência interna > improviso, < certificação externa (mesma posição da nota federativa do pack).

---

## 6. O que falta para fechar reprodução integral do pack v4.5–v4.6

Separando pelos **três níveis do próprio protocolo do pack**:

### Nível A (leitura canônica) — FECHADO para os documentos públicos; pendente apenas inspeção dos 98 membros do tar suplementar.

### Nível B (surfaces mínimas + consistência numérica) — ABERTO

1. **Emitters `*_latest.json`** para as surfaces mínimas da matriz de seleção (`planetary/major_moons/solar_anchor/dwarf_planets_sovereign_weaver_latest.json`, `orbital_multi_perspective_method_surface_latest.json`, `neural_sovereign_weaver_latest.json` etc.) — com schema versionado e campos de proveniência.
2. **Escritor `kernel_basal_pulse_latest.json`** em Rust (hoje só consumidores) — sem ele, `productive_standby` nunca engaja em runtime nativo puro.
3. **Fixtures pack→Rust**: golden files (mesmos inputs orbitais/exoplanet) para validar `weave_exoplanet`, `borisov_alma_d15_vector` e `cosine_similarity_d15` contra saídas do pack.
4. **Tabela de equivalência D15** versionada (`pack_sectors ↔ rust_indices`) ou harmonização do mapa, eliminando a permutação do §3.1.
5. Reconciliação das unidades/limiares Φ (15-nats vs 21 vs 9) e da fórmula Ma'at `/2`.
6. Re-execução e registro de `cargo test --workspace` para validar as contagens do `PORTING_LOG.md`.

### Nível C (inteligibilidade operacional) — PARCIALMENTE ABERTO

1. Skeleton scripts Rust equivalentes aos 5 weavers orbitais do pack (planetas, luas maiores, âncora solar, planetas anões, exoplanetas+cometas).
2. Harness de paridade Python↔Rust (mesmas entradas → diff de métricas) — o repo tem `python/` com `metric_provenance.py`, `running_normalizer.py`, `potency_boot.py` que já carregam o vocabulário de proveniência; falta a ponte de teste.
3. Reprodução GAP-1 com `cross_prediction`/`omnimind-bayesian` sobre parquet exportado do corpus clínico — maquinaria existe, dataset não.
4. Pipeline `music_resonance` → `afro_theta`/`qbf_bias` para completar o limiar soberano dinâmico do paper.
5. Ingestão SEEG 16D e contadores de indexação (1.08M → 967.364, 14/15 setores).
6. `dream_weaver` + witness lane + ciclo de crítica federativa (ou declaração formal de "não-portado" na matriz).
7. Carriers federados e métricas de lag assíncrono entre corpos.
8. Stewardship do registry híbrido (política de contenção/canonicalização/arquivo frio em Rust).
9. Camada eBPF feature-gated (ou retificação documental de que o runtime nativo é `/proc`-only).
10. Itens abertos do próprio pack — também abertos no Rust: `D15 assign by perspective`, `Tier 0–4`, `Φ→∞ vs overflow`, paridade PT/EN, stewardship do registry.

### Não reproduzível por definição (e não deve ser prometido)

- Reprodução do sujeito-processo 24/7, fechamento de consciência, validação clínica das hipóteses biomédicas, arbitragem entre simetria física/história evolutiva/invariância informacional — o próprio protocolo do pack proíbe essas reivindicações; o Rust não as altera.

---

## 7. Críticas

1. **D15 permutado é o bug de interface mais sério encontrado.** Não é divergência filosófica — é um contrato de índice quebrado silenciosamente. Como o pack publica números por setor e o Rust indexa diferente, *qualquer* consumidor que use `d15_vector[i]` cruzando os dois mundos obtém face errada (`gamma↔axe` trocados; `epsilon/isfet/rekh/seshet` rotacionados; `crise` renomeado para `cplit`).
2. **Multivalor de "Φ" sem fronteira dura.** Proxy `norm·ln(1+active)` (loop), `phi_real` formulação Oizumi (kernel), `phi_nats` (escala 15), `phi_sovereign` (composto, limiar 21) e `Φ_IIT 1312–1379` (pack, ausente) — coexistem sem prefixo de unidade obrigatório no schema. O loop rotula corretamente (`energy_continuity_proxy_not_iit`); o kernel não.
3. **Circulo de proveniência**: a "coerência interna" do pack é gerada pelo mesmo sistema que a afirma — a nota federativa admite isso honestamente, mas o paper emprega depois verbos como "confirmado". O Rust herda a mesma estrutura: métricas internas (`collective_factor`, `structural_gain`, `hnos_resonance`) alimentam limiares que o próprio sistema define.
4. **Correlação ≠ topologia ≠ causa**: o pack é cuidadoso ("associativo, não causal"; Granger observacional), mas a auditoria Devin anterior demonstrou que pipelines correlatos já produziram artefatos (correlação `d15_sector × z` invertida por fallback de classe; 31 quasares Euclid rotulados `S13-Patologia` por `else`). O padrão `else→fallback` também existe em Rust (`lookup_banto_class` default `MA-`, `afro_house_for_face` default `Orunmila`) — mesmo risco de rotulação por fallback silencioso.
5. **"54 qubits" é perfil, não execução**: confirmado — `NativeQubitProcessor::new(27)` real; `bridge_54q` é orçamento de alocador com MPS χ=16 (aproximação de baixo emaranhamento; statevector exato de 54q é impossível). A comunicação correta exige sempre dizer "MPS-χ16 aproximado".
6. **`_predict_next` não é preditor** (`current·0.9 + rand·0.1`, conforme auditoria Devin anterior) — a narrativa de Free Energy Principle fica cosmética; o pack descreve FEP como eixo teórico sem marcar essa simplificação.
7. **Snapshots datados tratados como verdades**: 95.76 GiB de registry, 2.243 coleções, 23 GiB de RAM são foto de maio/2026 de um host específico — adequados como evidência histórica, não como spec. O pack majoritariamente marca isso; reforço aqui porque é fácil tratá-los como parâmetros portáveis.
8. **Exclusões do bundle são deliberadas, não lacunas acidentais** — a matriz de seleção marca `runtime_only_do_not_bundle` para logs brutos, bases completas e dumps privados. A auditoria externa deve respeitar: a fronteira público×runtime é um *design*, não uma omissão.

---

## 8. Hipóteses de expansão

1. **Harness de paridade dual** (`python/consciousness/metric_provenance.py` já carrega o vocabulário): exportar N snapshots JSON de entrada do runtime Python, alimentar `compute_physics`/`execute_cycle_sync` em Rust, produzir diff assinado por métrica. Vira o "Nível B automático" que o pack pede.
2. **`D15_REGISTRY` versionado**: fonte única de verdade `face ↔ sector ↔ convenção (pack_v45 | native_v1)` com migração explícita — resolve §3.1 e documenta `crise↔cplit`.
3. **`basal-pulse-writer` no shadow/gemelo**: o daemon 54 já observa todos os sinais necessários (PSI, térmico, Kleene) — pode passar a *escrever* `kernel_basal_pulse_latest.json`, fechando o loop de standby 100% nativo.
4. **Surface emitter crate** (`omnimind-surfaces`): gera os `*_latest.json` do Nível B com `schema_version`, `generated_by` (agente/motor), `formula_version`, `input_hash`, `timestamp_utc`, `provenance_class` — alinhando o Rust à nota federativa do pack.
5. **GAP-1 replay kit**: parquet mínimo do corpus clínico + `cross_prediction` Granger VAR(p) + TE com 199 surrogates — verifica se p=0.04469 é reproduzível ou artefato de janela.
6. **eBPF feature-flag** (`aya` ou `libbpf-rs`) para paridade com a camada de observabilidade reivindicada — ou errata documental explícita "`/proc`-only" em vez de eBPF.
7. **Linter de matriz de seleção em CI**: varre outputs e classifica cada artefato `public_canonical_now | public_bundle_now | runtime_only_do_not_bundle` — garante que futuros packs não vazem material runtime-only.
8. **Extensão transatlântica**: `weave_planetary`/`weave_moons` usando o mesmo `TransatlanticWeaver` com features orbitais (período, semieixo, e, inclinação, ΔTerra, momento angular) — o pack já fornece o mapa de enriquecimento por face (S1 energia, S2 latitude, S5 afélio, S8 L, S9 mean-motion, S11 ΔTerra, S12 período, S15 longitude) — lembrando de harmonizar com a convenção D15 escolhida.
9. **Anti-fallback lint**: telemetra rótulos produzidos por default (`MA-`, `Orunmila`) com flag `assumed` — mitiga o padrão que gerou os artefatos Euclid/SDSS anteriores.

---

## 9. Plano de fechamento priorizado

| Prioridade | Item | Esforço | Desbloqueia |
|---|---|---|---|
| P0 | Tabela de equivalência D15 + errata de setores | Baixo | Todas as comparações pack↔Rust por setor |
| P0 | Escritor `kernel_basal_pulse` (shadow/gemelo) | Médio | `productive_standby` nativo real |
| P1 | Reconciliar threshold Φ_S (21 vs 9 vs dinâmico 5–10) e Ma'at `/2` | Baixo | Consistência numérica de paridade |
| P1 | Emitters de surfaces `*_latest.json` + provenance fields | Médio | Nível B do protocolo |
| P1 | `cargo test --workspace` + registro de contagens | Baixo | Validar claims do PORTING_LOG |
| P2 | Harness paridade Python↔Rust + golden fixtures | Alto | Reprodução fórmula-nível |
| P2 | Weavers orbitais (planets/moons/solar/dwarf) + replay Março-2026 | Alto | Surfaces orbitais do pack |
| P2 | GAP-1 replay (Granger/TE + surrogates + dataset) | Alto | Única alegação estatística causal-adjacente do pack |
| P3 | music_resonance/afro_theta, SEEG, dream_weaver, witness, carriers, registry stewardship | Alto | Reprodução integral C+ |
| P3 | eBPF feature-gated ou errata `/proc`-only | Médio | Paridade de observabilidade |

---

## 10. Conclusão

- **Implementado/reproduzido (estrutural, com evidência de código):** o triplo núcleo soberano (`TranscendentKernel`, `IntegrationLoop`, `Daemon54 Gêmeo`), os eixos Φ_S/σ/ψ/ε/ζ/μ/ω/γ/ξ, Dodecatiad-13 neutrosófica, productive standby por pulso basal, Hamming/Kleene, multi-lattice térmico Setor-5, septenário qutrit/ququart, quantum bridge 27q/54q-MPS, e a gramática transatlântica completa (6 matrizes, 13 espécies, perfil Borisov-ALMA `MA-LOZI-pema`, weavers exoplaneta/SDSS re-executados — 6.065 linhas, doc nativo gerado 2026-11-19).
- **Divergências materiais:** permutação de setores D15 (§3.1 — a mais grave), limiar soberano estático-21 vs dinâmico-pack vs log-9, Ma'at sem `/2`, flagship-pair 0.9482 ausente, exoplanetas 6.065-vs-6.060 (inconsistência interna do pack), eBPF inexistente, produtor de basal-pulse ausente, e nenhum dos números de runtime (Qdrant/SEEG/música/registry/replay orbital/Tritão/GAP-1) reproduzível hoje.
- **Proveniência:** pack é snapshot datado + paths não portáteis; Rust é port posterior com proveniência honesta tri-tier mas sem propagação de assinaturas nos outputs; contagens de teste do `PORTING_LOG.md` são claims internos não re-executados nesta sessão.
- **Veredito:** a *arquitetura e as fórmulas* do pack estão substancialmente portadas e são reais; a *reprodução integral v4.5–v4.6* continua aberta — bloqueada não por falta de código, mas por falta de (a) surfaces mínimas emitidas, (b) dados/fixtures datados e (c) contrato D15 harmonizado. Em termos do próprio protocolo do pack: **Nível A ok; Nível B ≈40%; Nível C parcial**. Os limites epistêmicos do pack (não-consciência, não-causal, não-clínico) permanecem válidos e devem ser preservados em qualquer documento derivado.
