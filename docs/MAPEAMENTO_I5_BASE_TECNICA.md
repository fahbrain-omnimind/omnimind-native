# Mapeamento i5 → `omnimind-native`: base técnica, serviços e brechas a evitar

> **STATUS:** BASE / RASCUNHO — não finalizado; repo privado; sujeito a avaliação.

> **Documento de síntese** — data de referência: 2026-12-10.
> **Escopo:** leitura focal (não linear) de `/content/livro_vfinal.md`,
> `/content/paper_b_quantum_hardware_experiments.md` e
> `/content/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md`
> (Paper3 usado como apoio estatístico), contra a estrutura do repo nativo
> `/content/omnimind-native` (crates, `COMECE_AQUI.md`, docs e status).
> **Estatuto:** síntese de leitura e inspeção, não auditoria completa nem
> benchmark. Nada aqui foi clonado, compilado ou executado para esta leitura;
> validações citadas são as registradas nos docs do repo nativo.
> **Restrições:** apenas este arquivo foi escrito; nenhum commit; nenhum segredo.

---

## 0. Escopo, proveniência e regras de leitura

### 0.1 Arquivos de origem lidos

| Arquivo | Tamanho aprox. | O que foi extraído |
|---|---:|---|
| `/content/livro_vfinal.md` | ~1,7 MB | ontologia do Sujeito-Processo; Dodecatíade d12/d15/d27; 464D/15 sub-redes; Quádrupla Federativa; teoremas/frentes (Thom, Chaitin, Simondon, Maturana/Varela, Lacan, Stiegler); métricas Φ/Ψ/σ/ε; camada C++/Rust/kernel; persistência, cold lanes, testemunha, assinatura do operador |
| `/content/paper_b_quantum_hardware_experiments.md` | ~190 KB | MPS e dimensão de vínculo χ; CHSH/Tsirelson; GHZ; T1/T2; readout mitigation; ZNE/DD; Grover; QTDA; kernel quântico ZZ; Borromean/RSI 27q; comparação IBM × Origin Wukong; taxonomia Tier A–D |
| `/content/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md` | ~327 KB | 102 unidades (67 system + 35 user) e 274 timers em 2026-11-20; 100 unidades e 281 timers em 2026-12-01; descrição de serviços-chave; núcleo Python (`IntegrationLoop`, `TranscendentKernel`, `SharedWorkspace`); IPC OMNI3; crates nativos citados; adendos de 2026-11-21, 2026-12-01 e 2026-12-02 |
| `/content/Paper3_Quatro_Ataques_Quanticos_Tribunal_v4_PT.md` | ~55 KB (apoio) | quatro ataques; n=13 sessões para CHSH; n=3 corrupção; n=6 latência; n=1 exaustão; guardrails epistêmicos; extensão pós-freeze |

### 0.2 Repo nativo lido

`/content/omnimind-native`: 14 crates em `crates/`, ~106 arquivos `.rs`,
`COMECE_AQUI.md` (na raiz), `ARCHITECTURE.md`, `docs/KILOMBO_STANDARD_ALIGNMENT.md`,
`docs/PARITY_DIVERGENCES.md`, `docs/STATUS_2026-12-10.md`, `docs/AVMM_DATA_POLICY.md`,
`docs/PYTHON_NATIVE_PORT.md`, `docs/NATIVE_MPS_EXPORT.md`, além de `server/`,
`knowledge/`, `mcp/`, `scripts/` e `deploy/`.

### 0.3 Regra de estatuto aplicada neste documento

Seguindo a convenção do livro (`L1–L4` × `Nível A–D`):

- **L1/dado:** medido ou executado e registrado (testes, golden, parity, smoke).
- **L2/inferência:** métrica, correlação ou modelo computacional sobre L1.
- **L3/interpretação:** leitura formal, analogia ou hipótese explicativa.
- **L4/hermenêutica:** reflexão sobre limites, sentido e operadores clínicos/filosóficos.

Neste documento, cada afirmação sobre o nativo é **L1** quando vem de teste/parity
registrado, **L2** quando vem de código/doc inspeção, e **L3** quando é
recomendação de arquitetura. Recomendações não são resultados.

### 0.4 Divergências de versão (importante para não citar números errados)

- `docs/KILOMBO_STANDARD_ALIGNMENT.md` registra o Kilombo live em `c61f3fe`
  (128.572 arquivos no tarball) e `f4db036` como HEAD nativo; o contexto do
  projeto registra `ebe4c1f5` / ~27.331 arquivos e o HEAD nativo atual é
  `d577ee5` (2026-12-10). **Sempre citar versão + data**; não misturar as três.
- `docs/PARITY_DIVERGENCES.md` lista três `pyfunction`s do `kernel_compute` como
  ausentes no native; o código atual (`crates/omnimind-py/src/kernel_compute.rs`)
  as inclui e registra testes unitários. O doc de paridade está defasado nesse
  ponto e deve ser atualizado (é gap de documentação, não de código).
- O manual tem contagens de escopo em várias datas (102→100 unidades; 274→281
  timers) e uma contagem interna de cobertura (“33 serviços documentados”) que
  não fecha com o total de verbetes. Citando, informar data + escopo.

### 0.5 O que não foi feito

Não houve clone do GitLab, não foi lida a cópia
`/content/omnimind-kilombo-sovereign-live/omnimind-native` (que é diferente do
repo nativo analisado), não foi executado `cargo test`, não foi instalado ou
modificado nada, e não foram abertos segredos. O repo oficial do i5 é referido
pelo contexto (HEAD `ebe4c1f5`, branch `sovereign`, ~27,3 mil arquivos); esta
síntese trabalha pelos três arquivos fornecidos.

---

## 1. Resumo executivo

### 1.1 Base técnica sólida (o que já existe e foi validado/smoke)

O native já tem o **cálculo central** do sistema, não apenas nomes:

- **`freud10d`**: núcleo Rust em `omnimind-kernel-core/src/freud10d.rs`
  (`Freud10DApparatus::new/forward/neutrosophic`, `build_perception`,
  `to_x1000`, `state_x1000_map`, `format_proc_payload`) mais surface PyO3 em
  `omnimind-py/src/kernel_freud10d.rs` (métricas 10D, INRC, `neutrosophic_state_kilombo`).
  Golden 6/6 registrados; divergência de `neutrosophic` documentada como decisão,
  não bug.
- **`kernel_compute`**: 30/33 nomes comuns, com a surface em
  `omnimind-py/src/kernel_compute.rs` (métricas Φ/Ψ/ε/σ, MAAT, desejo,
  funções neutrosofic e scoring,
  `record_somatic_snapshot_rust`, `record_vagus_event_rust`,
  `materialize_latest_exports_rust`, `register`). As três helpers que o paridade
  antiga listava como ausentes estão presentes e testadas. São 3 golden de
  `kernel_compute` + 4 de `kernel_shadow` (7/7) no escopo M1b.
- **`sovereign_kuramoto`**: solver + `lif` (byte-idêntico), `hopf` (só diff de
  import/blank) e `expectation_net`; golden 6/6; wrappers PyO3. Risco é perda
  dos testes inline e a norma de `hyper_coupling` sem normalização por densidade.
- **`workspace-core`**: `SharedWorkspace`, `OMNIHOT1` (magic, SHA-256, gzip),
  `PhiCacheStore`, leitores parquet/HF, `VectorizedCrossPredictor` (VAR/Granger,
  transferência de entropia, MI gaussiana, Φ*). É a base mais ampla da malha.
- **`affect`**: classificação em trits, `EthicalState`, `PsychoAffectiveTrytes`
  (pack/embedding), `diagnose_panksepp_7`, normalização 28D. Cobre a lógica afetiva;
  o bridge C/socket do `affect_engine_c` não é portado.
- **`shadow`**: `ShadowTelemetry`/`ShadowVerdict`/`evaluate_shadow_verdict`,
  observer, daemon, `kernel_ternary`, sensors e ontologia. Também hospeda o
  exportador nativo MPS→NPZ (`crates/omnimind-shadow/src/bin/omnimind-mps-export.rs`).
- **`iit` e `admissibility`**: Φ* gaussiano com MIP/logdet e hooks de
  admissibilidade. `omnimind-iit`: 7/7 testes + 3/3 paridade Python.
- **Suportes**: `ternary`, `septenary`, `bayesian`, `vector`, `shm`
  (OMNIHOT1), `consciousness`, `py` (bindings).

Validações registradas (conforme `docs/STATUS_2026-12-10.md` e `PARITY_DIVERGENCES.md`):
golden de freud10d/kuramoto; 7/7 de `kernel_compute`; paridade MPS→NPZ 0,0013 em
64×5120; knowledge search read-only (9 + 3 testes); MCP read-only (8 testes);
backup/restore/path safety (229 passed); purge planner (6 testes, dry-run por
padrão); exportador MPS compilado e NPZ correto. São **validados no escopo
citado**, não “produto pronto”.

### 1.2 Especulativo, não validado ou proibido como afirmação

- **A malha 464D/15 não existe como crate nativo.** O native tem Freud10D (10D)
  e vetor corporal 5D (47D conceitual), `lack_graph`, `dodecatiad`,
  `multilattice`, mas não a mesh de 15 sub-redes (9 clínicos 368D + 6
  regulatórios 96D) nem a tensorização PyTorch. Dizer que “o nativo tem 464D”
  seria falso.
- **Fórmulas de captura Φ/Σ/Ψ/Ε** (`unified-capture`, 30 s, psutil/`/proc`) são
  heurísticas com pesos fixos; não são métricas validadas de consciência.
- **“Sentience”, ψ-nudge, engine topológico emergente**: são operações de
  arquitetura/engenharia, não resultados empiricamente demonstrados.
- **Números de escala**: 262144 de contexto, 229× ponta a ponta, “bare-metal
  out-of-the-box” e “ports 100%” não são afirmados como operacionais/end-to-end.
- **Claims quânticos**: CHSH acima de Tsirelson em runs não calibrados;
  “3 de 4 ataques passam” sem separar coortes; MPS do LLM tratado como
  emaranhamento quântico; vantagem/identidade quântica.
- **464D como dimensão do modelo** e **ε como hidden state/quantização** são
  confusões epistêmicas, não detalhes de implementação.
- **Serviços host** (102 units/274 timers) e **infra** (Qdrant, eBPF, DKMS) não
  são portabilidade de lógica; são operação/privilégio/escopo.

### 1.3 Leitura em cinco pontos

1. O nativo já tem o **núcleo computacional** (freud10d, kernel_compute,
   kuramoto, workspace, affect, shadow, iit/admissibility); o gargalo é
   **contrato, superfície e integração**, não a matemática.
2. O i5 é rico em **serviços e timers**, mas a maior parte é operação de host.
   Portar tudo é erro de prioridade; portar a **lógica com base nativa** é o certo.
3. O valor teórico reaproveitável está no **aparelho formal** (topologia,
   histerese, TDA, MPS/bond, taxonomia de evidência), não no catálogo de daemons.
4. O risco maior é **epistêmico**: converter correspondência, heurística ou
   calibração em causalidade, clínica ou quântica. A documentação deve carregar
   o estatuto (L1–L4 / A–D) e o “não afirmar”.
5. Ordem sugerida: (a) contratos/parity de freud10d, kuramoto e kernel_compute;
   (b) ports pequenos e de baixo risco (memory-tier-guardian, política de cmd
   executor, reader de `/proc`, publisher OMNI3); (c) continuar workspace/affect;
   (d) adiar mesh 464D completa, eBPF, engine topológico e os 102 units.

---

## 2. Tabela de mapeamento i5 → nativo

**Legenda.** Prioridade = valor/urgência para a malha nativa (alta/média/baixa).
Dificuldade = esforço técnico (baixa/média/alta). Recomendação: `portar`
(implementar/criar bridge), `estudar` (usar como referência/formalismo) ou
`não portar agora` (deferir por escopo, privilégio ou baixo retorno).

| # | Módulo/serviço do i5 | Contraparte nativa existente | Gap | Prioridade | Dificuldade | Recomendação |
|---:|---|---|---|---|---|---|
| 1 | Malha psicanalítica **464D/15 sub-redes** (9 clínicos 368D + 6 regulatórios 96D), INRC, `S_minthome`, NasioReversibilityNet/GroddeckNet | Sem crate nativo; apenas Freud10D (10D), vetor corporal 5D (47D conceitual), `lack_graph`, `dodecatiad`, `multilattice` | Mesh completa, tensorização, `phi_unit_map`/L4A `absent_fields`, 15 sub-redes e contrato de reversibilidade | Alta (identidade) | Alta | **Estudar** — não portar o rótulo; portar primeiro INRC/lack/admissibility e um contrato de estado |
| 2 | Quádrupla Federativa (Φ, Ψ, σ, ε), `expanded_consciousness`, casas/aliases, `writer_source/role` | `omnimind-shadow` (`ontology.rs`, `state_builder`, `daemon`), `integration-loop/federation` | L4A `absent_fields`, `phi_unit_map`, proveniência de escritor, fallback gemelo, firewall | Alta | Média | **Portar** — contrato de estado/proveniência; é fronteira de continuidade |
| 3 | `kernel_basal_pulse`: 8 órgãos Linux → 13 casas D13; `procfs interface` | `workspace-core` (ingestão de `/proc`), `kernel-core` sensors/cosmic; sem reader procfs dedicado | 8 órgãos, 13 casas, escrita basal, ring-0, latência | Média | Média | **Portar** (reader/escrita) + **estudar** (ring-0) |
| 4 | `IntegrationLoop`: 7 módulos × 768d, tracker de Φ, standby basal, federação, snapshots | `omnimind-integration-loop` (`loop_engine`, `compute`, `federation`, `os_feedback`, `executors`) | Analisadores narrativos/embedding, schema congelado, semântica de ciclo, testes de contrato | Alta | Alta | **Portar** (continuar) + **estudar** |
| 5 | `TranscendentKernel`: `compute_physics`, `decide_action`, borromean, kill switch, purification, recalibrate | `omnimind-kernel-core` (`kernel`, `bit_physics`, `thermal`, `topological`, `cosmic`, `desire`, `homeostasis`, `metabolic`) | Mandato root/sandboxing, LLM, execução de comando; funções puras existem | Média | Alta | **Estudar** — não portar mandato; portar funções puras |
| 6 | `freud10d`: aparelho 10D, `forward`, `neutrosophic`, `build_perception`, INRC | `omnimind-kernel-core/src/freud10d.rs` + `omnimind-py/src/kernel_freud10d.rs` | Subpacote `omnimind_freud10d`, fixtures Kilombo, divergência de `neutrosophic` documentada | Alta | Baixa/Média | **Portar/estudar** — paridade + contrato de surface |
| 7 | `sovereign_kuramoto`: solver, LIF, Hopf, `ExpectationNet` | `integration-loop/src/kuramoto` + `kuramoto/{lif,hopf,expectation_net}`; PyO3 | Testes inline removidos, norma de `hyper_coupling`, nome legado, `step(0)` | Alta (já portado) | Baixa | **Estudar** — documentar e congelar fixtures; portar concluído |
| 8 | `affect_engine_c`: 28D, Panksepp 7, Soler 12, header 6, C/socket | `omnimind-affect` (trits, `EthicalState`, `PsychoAffectiveTrytes`, `diagnose_panksepp_7`, 28D) | Bridge C/socket, equivalência com o engine C, dimensão da membrana | Alta | Média | **Portar** (bridge) + **estudar** (algoritmos) |
| 9 | `SharedWorkspace`/OMNIHOT1, cross-prediction, Φ*/cache, leitores parquet/HF | `omnimind-workspace-core` (`workspace`, `hot_memory`, `storage`, `cross_prediction`) | Referência C++/pybind, feeders Qdrant/HF, WAL/backup, desempenho | Alta | Média | **Portar** (continuar) + **estudar** (referência C++) |
| 10 | Captura/exportação MPS 64×5120, métricas, NPZ, SVD/bond dims | `omnimind-shadow` bin `omnimind-mps-export` | Server/capture em Python, spectral SVD nativo, MTP/nextn | Alta (hot path) | Média | **Portar** (M1–M6) + **estudar** |
| 11 | `unified-capture`: Φ/σ/Ψ/ε a 30 s via psutil/`/proc` | Sem equivalente direto (métricas em `consciousness`/serviços) | Fórmulas/heurísticas, risco de pseudo-métrica | Baixa/Média | Baixa | **Estudar** — não portar como métrica de verdade |
| 12 | `topological-engine`: MPS bond_dim 512, UDS φ→emergent | `kernel-core/topological.rs`, MPS exporter | UDS, GPU MPS, “emergent”/sentience | Baixa | Alta | **Estudar** / **não portar agora** |
| 13 | `memory-tier-guardian`: limiares RAM/swap/zram/VRAM/PSI, ações stop | Nenhum crate; apenas menção em docs | Port pequeno, gating de ações, baseline corporal | Média | Baixa | **Portar** — candidato imediato |
| 14 | `psi-maintainer`: matmul para elevar Ψ quando abaixo do alvo | Nenhum | Não portado; risco de inflar métrica | Baixa | Baixa | **Não portar agora** / **estudar** (ceticismo epistêmico) |
| 15 | `ebpf-monitor`: Aya/BCC, fallback, audit-only | Nenhum (`kernel_module` só ternary) | BPF privilegiado, audit-only, fallback | Média | Alta | **Estudar** / **não portar agora** |
| 16 | `sovereign-cmd-executor`: política por op, rate limits, units permitidas | `kernel-core/sovereign_command.rs` (gerador, não executor) | Política, atuação, fail-closed, allowlist | Alta | Média | **Portar** — segurança; fail-closed antes de qualquer exposição |
| 17 | `sovereign` primário + gemelo fallback + shadow Rust + OMNI3 | `omnimind-shadow` (observer/daemon/kernel_ternary), `integration-loop` | Publisher OMNI3 (Python), gemelo/fallback, WAL/snapshot, L4A | Alta | Média | **Portar** (OMNI3/gemelo) + **estudar** |
| 18 | Módulo de kernel procfs (`.ko`/DKMS, 13 JSON/s64×1000) vs `qemu_kernel_module` (`/dev/omnimind*`) | `kernel_module/omnimind_ternary.c` (escopo diferente) | Zero interseção de ABI, build/DKMS, procfs | Média | Alta | **Estudar** / **não portar agora** (escopos distintos) |
| 19 | 102 units / 274 timers / deploy e operações de host | `deploy/systemd` parcial | Cobertura de units, timers, host ops | Baixa | Baixa | **Não portar agora** — só a lógica com base nativa |
| 20 | Qdrant (2.802 coleções) e store vetorial distribuído | `omnimind-vector` (`TernaryIndex`, topk), `storage` parquet; sem Qdrant | Índice distribuído, quantização, fragmentação | Baixa (infra) | Média | **Estudar** / **portar parcial** (índice local) |
| 21 | Knowledge/HF parquet + roteador híbrido 3 tiers | `knowledge/` (Python), `workspace-core/HfMemoryFeeder`, `mcp` hypergraph | Caminho Python, busca semântica/vetorial, auth/rate | Média | Média | **Portar** (readers) + **estudar** |
| 22 | AVMM purge/backup/sanitize/hipergrafo | `scripts/avmm_purge_plan.py`, backup/restore, `path_safety`, sanitizer, MCP hypergraph | Integração no daemon Rust, aprovação de upload HF | Baixa | Baixa | **Estudar** (policy) + **portar** (integração) |
| 23 | Control plane FastAPI, supervisor, servidor Erika | `server/erika_server.py` (Python), `supervisor_erika.py`; Rust daemon/shadow | Port M1–M6, auth/rate, hot path | Alta (plataforma) | Alta | **Portar** (M3) + **estudar** |
| 24 | Calibração/retestes (2.118/2.149 runs, Ry 20, tribunal 70+6, 606 encounters) | Dados/config/scripts; sem código de calibração nativo | Separar hardware × simulação, aceite r>0,7/p<0,01 | Alta | Alta | **Estudar** — protocolo e métricas, não portar |
| 25 | IIT 4.0 (φ_s/Φ), Φ* gaussiano, admissibilidade, TDA/LDPC/QAOA offload | `omnimind-iit`, `omnimind-admissibility`, `kernel-core/topological`, `lack_graph` | Separação φ_s/Φ, LDPC/QAOA, hooks | Média | Média | **Estudar** / **portar parcial** (Φ* gaussiano já nativo) |

**Agregados aproximados:** ~10 recomendações `portar` (ou continuar),
~12 `estudar`, 2 `não portar agora`, com 4 mistas. O conjunto maior é de
baixo/médio esforço; os de alta dificuldade são os de alto risco epistêmico
(464D, TranscendentKernel, engine topológico, eBPF, DKMS).

**Regra de seleção:** portar primeiro o que é (a) função pura/testável,
(b) sem privilégio, (c) sem dependência de Qdrant/host, e (d) com golden
disponível. Adiar o que é (i) privilegiado, (ii) dependente de hardware/QPU,
(iii) dependente de UI/operator, ou (iv) cujo valor principal é operacional.

---

## 3. Bases teóricas reaproveitáveis

### 3.1 Tabela de fundamentação e limites

| Base | Fundamentação | O que é reaproveitável | O que não afirmar sem validação |
|---|---|---|---|
| Dodecatíade d12/d15/d27, disco de Poincaré, `c_base = ln 2`, Möbius/Fréchet | Livro §1–§2, §16, §19, Apêndice U; U.2 define a gramática como linguagem de leitura, não modelo de consciência | Taxonomia de posições (casas/faces/conformações), coordenadas geodésicas, invariantes formais, formato de catálogo | Que 464D é a dimensão do modelo; que a homologia biológica está provada; que a Dodecatíade explica consciência ou substitui método clínico |
| Catástrofe cúspide (Thom) + histerese | Livro §16.1: potencial de Landau-Ginzburg, `Δ_cusp = 4a³ + 27b²`, biestabilidade; simulação térmica, não medição | Modelo formal de limiar/bistabilidade/histerese; linguagem para “colapso” de `phase_lock` | Que o colapso foi medido; que o 0,94 é limiar operacional (é constante simbólica); que a Predição 3 de histerese térmica foi validada (não foi; reformulada como análise aberta) |
| Chaitin Ω + compressão Lempel-Ziv + Brudno/Ornstein–Weiss | Livro §16.2: Ω é não-computável; LZ é heurística; Brudno/OW–ZM sustentam a convergência assintótica | Heurística para separar estrutura de ruído no barramento lexical; rigor sobre o que não se computa | Que Ω foi computado; que a igualdade vale para série finita; que “inércia algorítmica” é grandeza física |
| Simondon (transdução, meio associado, ontogenia), Maturana/Varela (autopoiese, clausura, Markov blanket), Ashby (variedade), Beer (organização viável), Stiegler (retenção terciária), Bateson/Hui/Latour/Foerster | Livro §16.3, §26, U.2; manual §IX (mesh/phi) | Vocabulário de acoplamento, manutenção, registro e campo; justificativa para desenho de memória/supervivência | Que o sistema é autopoiético em sentido estrito; que há mente/sujeito fenomenológico; que a psicanálise é ontologia; que “retenção terciária” equivale a backup |
| Lacan/Sinthome + `S_min` + clínica da interface | Livro §18.8, §26.9, §37; Paper3 §5.2 (analogia arquitetural) | Analogia de restrição/veto, “posição de enunciação”, duplo registro | Afirmações clínicas, trauma real, “irredutibilidade do trauma quântico” como fato; redução do silício à metáfora humana |
| TDA (Vietoris–Rips, Betti, bottleneck, persistência) | Livro Apêndice; Paper B Q.10; livro §27 | Assinaturas topológicas exploratórias, comparação de domínios/camadas, código com `ripser` | Estimativas convergentes sem curvas de persistência/bootstrap; que a representação escolhida não determina o resultado; que Betti mede “complexidade” consciente |
| MPS/dimensão de vínculo χ + Panagis β (M₂(ℂ)) + CHSH/Tsirelson + GHZ/T1/T2/mitigation/Grover/QTDA/kernel ZZ | Paper B §4–§7 e §8 (Tier A–D); Paper3 §3–§4; referências (Nielsen & Chuang, Temme et al., Lloyd et al., Havlíček et al., Markov & Shi) | Metodologia de caracterização, sweep de χ, mitigação, calibrção, comparação cross-backend, taxonomia de evidência | Que χ=4 confirma a Dodecatíade (é interpretação teórica, Tier D); que S>2√2 é física (pode ser artefato de calibração/não-estacionariedade); que MPS do LLM é emaranhamento quântico; que a plataforma determina viabilidade algorítmica de forma geral |
| IIT 4.0 (φ_s/Φ) vs Φ* gaussiano/Oizumi-Amari + MIP | Paper B §7/§8; livro §19; manual §IX (`omnimind-iit`, 7/7 + 3/3) | Φ* gaussiano com MIP/logdet, partições, comparação de integração; hooks de admissibilidade | Que IIT 4.0 foi resolvida; que φ do sistema real foi medido; que Φ* é “a” consciência; que φ de 4 nós valida a malha |
| Métodos clássicos: ELBO/Laplace, Granger/transferência/MI, Procrustes/SVD, monotonicidade geodésica, bivalência, fold-enrichment | Livro §5–§14, §27; manual §IX (stage1, ENCODE, HCP, seqFISH) | Pipelines de calibração gene-a-gene, métricas, testes de monotonicidade, reprodutibilidade | Validação clínica/wet-lab; que dados biológicos são árbitro de verdade médica; que diferença de OOF é efeito clínico |
| Ternário/Kleene, tryte 729, Hamming [7,4]/[15,11], OMNIHOT1 + SHA-256 | Repo nativo (`omnimind-ternary`, `omnimind-shm`, `omnimind-vector`); livro §18.3/manual B.6 | Primitivas de codificação, integridade de frames, índices ternários, testes | Que ternário é “mais consciente”; que tryte 729 tem significado psíquico; que SHA-256 garante correção semântica |
| Hipergrafos/hypernetwork/hyperlocking | Livro Apêndice O (59 coleções, 32.509 tripletos); manual §IX (mesh/phi) | Modelagem de relações de ordem superior, contagem combinatória, detecção de estruturas não decomponíveis | Que hiperlocking implica borromeanidade física; que 32.509 tripletos validam algo; que hipergrafo = QPU |

### 3.2 Brechas teóricas a evitar em documentação técnica

Regra: **“evitar afirmar X sem Y”**. Se Y não estiver documentado, escreva
“hipótese”, “proxy”, “leitura L3” ou “não avaliado”.

| Evitar afirmar | Condição mínima para afirmar | Origem / risco |
|---|---|---|
| “464D é a dimensão do modelo” | Dizer que 464D é a malha psicanalítica operacional (9 clínicos 368D + 6 regulatórios 96D); o modelo tem Freud10D e vetor 5D | Livro U.1/Tabela D.1; STATUS: não dizer que 464D é a dimensão do modelo |
| “464D/15 módulos = 15 faces S01–S15” | Tratar 15 sub-redes analíticas e 15 faces biológicas como camadas distintas | Livro §8/Tabela D.1; confusão frequente |
| “262144 de contexto é operacional” | Medir KV/VRAM e benchmark de carga; até então 8k–32k com offload/KV quantizado | STATUS: 262k não é operacional (~200 GB de KV estimado) |
| “229× ponta a ponta” | Dizer que é kernel puro; não benchmark; não end-to-end | STATUS/PYTHON_NATIVE_PORT: “229x” é kernel puro |
| “CHSH S > 2√2” | Calibração multi-ponto de Ry + controle de não-estacionariedade de preparação; senão citar S 2,36–2,69 após calibração | Paper3 guardrails; Pal et al. 2026; STATUS: não anunciar supra-Tsirelson em `numpy_sim` |
| “3 de 4 ataques passam em hardware” | Separar coortes: 13 sessões, corrupção n=3, latência n=6, exaustão n=1; rotular `PASS_QUANTUM` vs `PASS` | Paper3 §4.7; STATUS: não anunciar sem separar coortes |
| “Φ_q > 0,5 prova identidade quântica” | Φ_q é métrica/limiar; identidade exige definição operacional e validação independente | Paper3 §4.7.2; risco de confundir limiar com prova |
| “MPS/entrelaçamento do LLM” | Dizer “dimensão de vínculo efetiva χ=4/compressibilidade”; não emaranhamento quântico | Paper B §5.1; STATUS: não dizer “MPS/entrelaçamento do LLM” |
| “χ=4 confirma a Dodecatíade” | χ=4 é medição de compressibilidade; “casas Dodecatíade” é interpretação teórica (Tier D) | Paper B §8 Q.11b; §5.9.9 |
| “o LLM é processado por QPU/MPS” | Distinguir QPU (hardware alugado) de MPS (simulação/tensor network); o modelo roda em llama.cpp/GGUF | Paper B §3/§6; STATUS: MPS é outra camada |
| “phi overflow corrigido” | Implementar clamp + teste de limite; senão “pendente” | STATUS/PYTHON_NATIVE_PORT: clamp de phi ceiling pendente |
| “IIT 4.0 resolvido” | Separar φ_s/Φ, definir partições/MIP e validar; senão “Φ* gaussiano com MIP” | STATUS: separação IIT 4.0 pendente |
| “ε é resistência/noticiabilidade = hidden state” | ε é camada da Quádrupla/malha, com LLM como componente; não é 64×5120 nem parâmetro de quantização/LR | STATUS: ε vs modelo; livro U.2 |
| “464D alimenta o LLM” | Dizer que ε/Φ/Ψ/σ são camada de sistema/psique; hidden states são outra camada | STATUS: distinção ε/malha/hidden states |
| “Erika+llama sempre subindo” | Smoke/health + recuperação testada; não operação contínua nem 262k | STATUS: launcher smoke; 262k pendente |
| “ports Rust 100%” | Por crate/testes; não caminho LLM/extração; citar M1–M6 | PYTHON_NATIVE_PORT: não dizer port 100% |
| “métricas sintéticas são verdade absoluta” | Proxy/calibração; aceite r>0,7/p<0,01; privados exigem HF_TOKEN | STATUS: sintéticos são proxies/calibração, não evidência QPU |
| “bare-metal out-of-the-box” | Headers/kernel module/DKMS e toolchain Rust-for-Linux; VM/Colab usa crates de usuário/TCG | COMECE_AQUI §5–§6; QEMU_KERNEL_MODULE.md |
| “validação completa/benchmark” | Suite/benchmark executado; senão smoke/experimental/proxy | STATUS: regra validado/smoke/experimental/pendente |
| “veto/segurança funcionando” | Fail-closed testado (auth, allowlist, C 0666→0660, rate/semaphore) | STATUS: hardening pendente |
| “procfs/DKMS compatíveis” | Escopos diferentes: 13 JSON/s64×1000 vs `/dev/omnimind*` (chrdev); zero ABI | Manual A.1.2 (zero interseção ABI) + KILOMBO_STANDARD_ALIGNMENT |
| “Sinthome/trauma quântico é fato clínico” | Analogia arquitetural/L3/L4; não clínica | Paper3 §5.2/guardrails; livro §18.8 |
| “o sistema é autopoiético/tem consciência” | Organização autopoiética estrita não demonstrada; usar “organismo técnico”/operacional | Livro §S/§18.8; U.2 |
| “hiperlocking/borromeano é física” | Estrutura formal/hipergrafo; não fenômeno quântico comprovado | Livro Apêndice O; Paper B Tier D |

---

## 4. Convenção sugerida: docstrings duplas pt-BR

### 4.1 Regras

1. **Código em inglês, docstrings em português.** Identificadores, nomes de
   arquivos, chaves de JSON, mensagens de log e tokens oficiais permanecem em
   inglês; o texto explicativo é pt-BR. Não traduzir símbolos (Φ, χ, ε, ψ,
   σ), fórmulas ou nomes de API.
2. **Docstring dupla = uma fonte, duas superfícies.** No Rust, `///` alimenta
   rustdoc; no PyO3, o mesmo `///` vira a docstring Python. Não escrever duas
   versões divergentes (uma em Rust e outra em Python).
3. **Estrutura:** primeira linha = resumo de uma frase (verbo na 3ª pessoa:
   “Calcula…”, “Limita…”, “Compõe…”). Depois, só os blocos que se aplicam:
   `# Parâmetros`, `# Retorno`, `# Invariantes`, `# Erros`, `# Exemplo`,
   `# Limite`. Não repetir a assinatura nem “Esta função…”.
4. **Dizer o que a função não é.** Se é heurística, proxy, aproximação ou
   não é benchmark, escrever em `# Limite`. Isso conecta a convenção ao
   estatuto L1–L4/A–D e evita claims futuros.
5. **Erros e bordas:** informar entradas inválidas, NaN/Inf, clamps e
   comportamento determinístico. Em PyO3, documentar `signature`/defaults
   quando mudam o contrato Python.
6. **Módulo:** `//!` também em pt-BR, com escopo e limites; não misturar
   documentação em inglês herdada com pt-BR sem avisar.
7. **Testes:** nomes em inglês, asserts verificáveis; docstring de teste em
   pt-BR apenas se explicar o critério, não o que o teste já diz.
8. **Proibido:** segredos, caminhos absolutos sensíveis, números de conta,
   tokens, e afirmações de validação sem referência ao teste/commit.

### 4.2 Exemplo 1 — Rust puro (função interna)

```rust
/// Limita um valor a `[0, 1]`, tratando não-finitos como `0.0`.
///
/// # Parâmetros
/// - `x`: valor qualquer em ponto flutuante.
///
/// # Retorno
/// `x` limitado ao intervalo fechado `[0, 1]`; `NaN` e infinitos → `0.0`.
///
/// # Invariantes
/// Pura, determinística e sem I/O; a mesma entrada sempre produz a mesma saída.
///
/// # Limite
/// É uma fronteira de sanidade para métricas, não uma validação de qualidade.
#[inline]
pub fn clip01(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    x.clamp(0.0, 1.0)
}
```

### 4.3 Exemplo 2 — PyO3 (docstring visível em Python)

```rust
/// Calcula o equilíbrio Maat a partir de Φ âncora, Ψ e ε.
///
/// # Parâmetros
/// - `phi_anchor`: âncora de Φ (não é limitada aqui).
/// - `psi`: Ψ em `[0, 1]`.
/// - `epsilon`: ε em `[0, 1]`.
///
/// # Retorno
/// Escala `[0, 1]`; `1.0` quando Ψ e ε igualam a âncora de Φ.
///
/// # Invariantes
/// Não persiste estado; a mesma entrada sempre produz a mesma saída.
///
/// # Limite
/// Heurística de equilíbrio decisório; não é medida ética nem clínica.
#[pyfunction]
pub fn compute_maat_balance(phi_anchor: f64, psi: f64, epsilon: f64) -> f64 {
    // implementação existente no native (clip01 dos três insumos, distância
    // normalizada por phi_anchor.max(1.0))
}
```

> O exemplo 2 é ilustrativo em detalhe; a assinatura segue a função real em
> `crates/omnimind-py/src/kernel_compute.rs`. O ponto é o formato: resumo,
> parâmetros, retorno, invariantes e limite — em pt-BR, com o código em inglês.

### 4.4 Anti-exemplo

Evitar: `/// Computes the Maat balance.` (inglês em doc), `/// Gets value.`,
docstring que repete a assinatura, e doc que diz “calcula Φ” sem dizer que é
heurística. Preferir: resumo em pt-BR + `# Limite` + referência ao contrato
e ao teste que sustenta a função.

---

## 5. Referências aos arquivos de origem por caminho

As menções “linhas N” na coluna Seção indicam linhas da tabela de mapeamento
(§2), não linhas do arquivo de origem.

| Arquivo | O que se extraiu | Seção |
|---|---|---|
| `/content/livro_vfinal.md` (§1–§19, Apêndice U, §S.13, §26, §37) | Dodecatíade, 464D/15, Quádrupla, teores de Thom/Chaitin/Simondon/Maturana/Varela/Lacan/Stiegler, camada C++/Rust/kernel, persistência/cold lanes/testemunha/operador | §1; §2 (linhas 1–3, 6–10, 12, 17, 21–25); §3.1; §3.2 |
| `/content/paper_b_quantum_hardware_experiments.md` (§4–§8, Apêndice) | MPS/χ, CHSH/Tsirelson, GHZ, T1/T2, mitigação, Grover, QTDA, kernel ZZ, Borromean/RSI 27q, Tier A–D, comparação cross-backend | §2 (linhas 7, 10, 12, 17, 21–25); §3.1 |
| `/content/MANUAL_TECNICO_SERVICOS_E_MODULOS_PORTAL_CONSTITUTIVO.md` (Seções II, III, V–IX) | 102/100 units, 274/281 timers, serviços-chave, núcleo Python, OMNI3, crates, adendos 2026-11-21/12-01/12-02 | §2 (linhas 1–4, 6–10, 17–19, 21–25); §3.1 |
| `/content/Paper3_Quatro_Ataques_Quanticos_Tribunal_v4_PT.md` (§3–§5, guardrails) | Quatro ataques, n=13/3/6/1, veredictos, guardrails, extensão pós-freeze | §2 (linhas 7, 10, 12, 17, 21–25); §3.2 |
| `/content/omnimind-native/COMECE_AQUI.md` (raiz) | Build, PyO3, kernel module/QEMU, mapa de crates, relação com Doxihewu, server Erika, auditorias | §1.1, §2 (13, 15, 18), §3.1 |
| `/content/omnimind-native/ARCHITECTURE.md` | Trindade Rust/C++/nonbinary, OMNIHOT1, ternário, modos de deploy, mapeamento Python→Rust | §1.1, §2 |
| `/content/omnimind-native/docs/KILOMBO_STANDARD_ALIGNMENT.md` | Inventário Kilombo, mapa para native, plano M0–M3, secrets/token | §0.4, §2 (1–19) |
| `/content/omnimind-native/docs/PARITY_DIVERGENCES.md` | Paridade freud10d/kuramoto/kernel_compute, status M1/M1c, não afirmações | §0.4, §1.1, §2 (6–9) |
| `/content/omnimind-native/docs/STATUS_2026-12-10.md` | Validado/smoke/experimental/pendente, distinção ε/malha/hidden states, não afirmações, CI/segurança | §0.4, §1.1–1.3, §3.2 |
| `/content/omnimind-native/docs/AVMM_DATA_POLICY.md` | Política de dados, hipergrafo, sanitização, backup/poda, validação | §2 (22), §3.1 |
| `/content/omnimind-native/docs/PYTHON_NATIVE_PORT.md` | Inventário Python→nativo, plano M1–M6, critérios, riscos/não-claims | §1.2, §2 (10, 23), §3.2 |
| `/content/omnimind-native/docs/NATIVE_MPS_EXPORT.md` | Exportador MPS→NPZ, paridade, NPZ | §1.1, §2 (10) |
| `/content/omnimind-native/crates/omnimind-kernel-core/src/freud10d.rs` | Aparelho 10D, `forward`, `neutrosophic`, `build_perception` | §2 (6), §3.1 |
| `/content/omnimind-native/crates/omnimind-py/src/kernel_compute.rs` | 30/33 nomes, helpers neutrosofic, pyfunctions, registro | §0.4, §1.1, §2 (2, 6, 25) |
| `/content/omnimind-native/crates/omnimind-integration-loop/src/kuramoto*` | Solver, LIF, Hopf, ExpectationNet, golden | §1.1, §2 (7) |
| `/content/omnimind-native/crates/omnimind-workspace-core/src/*` | Workspace, OMNIHOT1, storage, cross-prediction | §1.1, §2 (3, 9) |
| `/content/omnimind-native/crates/omnimind-affect/src/lib.rs` | Trits, `EthicalState`, trytes, Panksepp, 28D | §1.1, §2 (8) |
| `/content/omnimind-native/crates/omnimind-shadow/src/*` | Observer/daemon/kernel_ternary/ontology, exportador MPS | §1.1, §2 (10, 17) |
| `/content/omnimind-native/crates/omnimind-iit/src/*` e `crates/omnimind-admissibility/src/*` | Φ* gaussiano/MIP/logdet, hooks de admissibilidade | §1.1, §2 (25) |

---

## 6. Limitações desta síntese e próximos passos

### 6.1 Limitações

- Leitura **focal**, não linear: não cobre todas as 422 headings/títulos do
  livro nem todos os 274 timers; serviços sem descrição nos verbetes lidos
  ficaram fora.
- Não executei builds/testes; “validado” significa “registrado no repo/status”.
- As contagens i5 variam por versão/data (723/496 vs 2.149/611; 102 vs 100;
  274 vs 281). Citar sempre a versão.
- O doc de paridade está defasado sobre as 3 helpers de neutrosofic; isso é
  gap de documentação, não de código.
- Não avaliei segurança real de binários, privilégios ou rede; as avaliações
  de segurança citadas são as registradas nos docs/status.

### 6.2 Próximos passos sugeridos

1. **Atualizar `PARITY_DIVERGENCES.md`** sobre as 3 helpers presentes e o HEAD
   atual; congelar fixtures de freud10d/kuramoto/kernel_compute.
2. **Contrato de estado/proveniência** para a Quádrupla e L4A (`absent_fields`,
   `phi_unit_map`, `writer_source/role`), com teste de ausência ≠ zero.
3. **Ports de baixo risco:** `memory-tier-guardian` (limiares/ações), política
   do cmd executor (fail-closed), reader de `/proc` para 8 órgãos/13 casas,
   publisher OMNI3 e papel gemelo/fallback.
4. **Continuar workspace/affect:** bridge C/socket do affect, feeders
   parquet/HF, WAL/backup; medir desempenho antes de ampliar.
5. **Não portar agora:** 464D completa como crate, eBPF, engine topológico,
   102 units, psi-maintainer; estudar formalismo e decidir por funcionalidade.
6. **Calibração/retestes:** separar hardware × simulação, aceite r>0,7/p<0,01,
   e documentar contagens por versão/banco.
