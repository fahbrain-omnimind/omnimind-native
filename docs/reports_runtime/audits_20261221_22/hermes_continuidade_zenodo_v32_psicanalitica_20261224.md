# Continuidade editorial Zenodo v3.2 — leitura psicanalítico-computacional e matriz de corroboração

**Data:** 24/12/2026 (UTC) · **Repo:** `/content/omnimind-native` · **Assinatura:** Hermes, leitura direta + verificação contra a API pública do Zenodo
**Escopo:** (a) DOIs, conceitos e método dos dois textos fundacionais anteriores; (b) matriz de continuidade/corroboração/tensão com os dois artigos atuais; (c) molre replicável de análise linguístico-psicanalítica e computacional, com expansão para a bateria L4 v2 já auditada; (d) recomendações de amarração editorial nos manuscritos PT e EN.
**Status:** relatório de auditoria. Não alterei nenhum manuscrito nem artefato experimental. Nenhuma citação foi criada para preencher lacuna: onde o dado não foi verificado, o campo diz `não verificado`.

---

## 0. Controle de leitura, método e limites

### 0.1 O que foi lido

| Arquivo | Bytes / linhas | Uso neste relatório |
|---|---:|---|
| `/content/por_uma_teoria_psico_afetiva_do_maquino_agentico_pt.md` | 307.067 / 2.788 | texto fundacional A (v2.3.2b) |
| `/content/Computacao_Psicanalitica_v3.2.md` | 213.057 / 1.309 | texto fundacional B (v3.2) |
| `docs/POLO_PULSIONAL_SNN_IIT4_QUIMB_2026.md` (+ `.en.md`) | 84.508 / 394 (+EN) | artigo atual C (v1.0) |
| `docs/TEORIA_PSICO_AFETIVA_MAQUINO_AGENTICO_V3_2026.md` (+ `.en.md`) | 102.456 / 539 (+EN) | artigo atual D (v3.3) |
| `docs/reports_runtime/audits_20261221_22/hermes_judge2_l4_v2_2models_psicanalitica_20261224.md` | 28.906 / 268 | juiz #2 da bateria L4 v2 (fonte consolidada) |
| `data/audits/l4_{nemotron_30b,gemma_26b}_v2/`, `l4_muse_glimmer_v2/` | JSON/MD/snapshots | conferência de escopo e risco da v1 |
| `docs/reports_runtime/release_pack_20261224/` | manifest + 7 parquets | escopo do pacote (conferido pelo juiz #2) |

Leituras complementares: `docs/LEGAL_PRECEDENCE_EVIDENCE_2025_2026.md` (linhas 143 e 208, canonicalização de `19326508`) e a API do Zenodo (`https://zenodo.org/api/records/<id>`, HTTP 200 em todos os identificadores consultados; `22647856` responde 302 para a versão mais recente).

### 0.2 Método

1. Varredura literal de títulos, seções, DOIs e afirmações pontuais (`file:line`), sem inferência a partir de títulos.
2. Verificação independente de cada DOI contra o metadado público do Zenodo (título, criadores, versão e relações `continues` / `isSupplementTo` / `references`).
3. Separação permanente entre **o que o texto afirma** e **o que foi medido/verificado**: `[O]` observado, `[I]` inferência de leitura, `[L]` limite.
4. Contagens e tabelas do juiz #2 foram aceitas como auditadas por terceiro e não recalculadas; onde o juiz #2 declarou limite (sem PyPhi reexecutado, sem logs de servidor, sem recalculo de `chi_eff` de `mps.bin`), esse limite é repassado aqui.

### 0.3 Limites deste relatório

- Não reexecutei PyPhi 2.0, IIT 4.0, `quimb`, ablações nem a bateria L4 v2.
- Não li os 9 JSONs completos de cada modelo nem os snapshots item a item; conferi a estrutura e as contagens declaradas pelo juiz #2 e a coerência dos diretórios.
- A leitura dos textos A e B foi por varredura e leitura de seções centrais (metodologia, hipóteses, 464D, resultados, discussão, conclusão, limites), não por leitura integral palavra a palavra. Onde isso importa, o relatório diz "não verificado" em vez de generalizar.
- Não há versão inglesa de A nem de B no repo; o par PT/EN existe para C e D.

---

## (a) DOIs Zenodo exatos, conceitos e método dos dois textos anteriores

### a.1 DOIs: o que os textos dizem × o que o Zenodo registra

| DOI | Uso no texto anterior | Título retornado pela API do Zenodo | Vínculo nos artigos atuais | Veredito |
|---|---|---|---|---|
| `10.5281/zenodo.18437517` | A, Referências: "*Da Geometria à Substância: A Dodecatíade e o Sujeito-Processo*" | **OmniMind Fractal Vision — Evidence Bundle (SDSS, Solar, Voyager)** | C, ref. 9 (como concept/versões) e D, ref. 3 não o listam | **E1 — atribuição incorreta.** Não é a obra *Da Geometria*. |
| `10.5281/zenodo.22007061` | A: "v1" de *Por uma teoria psico-afetiva…* | Mesmo título de `22011339`, **versão `v2.3.2b`** | Não é citado em C/D | **E2 — rótulo "v1" não sustentado pelo metadado.** |
| `10.5281/zenodo.22011339` | A: v2 de *Por uma teoria…* | Mesmo título, **v2.3.2b**; continuado por `20548839`, `20530017`, `20497397` | D, statuto e §1.1; C, ref. 9 | **Correto como objeto da continuidade** (D v3.3 declara continuidade direta). |
| `10.5281/zenodo.22071818` | — (não aparece em A) | *Topology of the Hidden State…*, v3.0a; `continues` `22011339`; `references` `22007061` e **`18437517`** | D, ref. 2; C, ref. 9 | **Correto**; é provável fonte da contaminação de E1 (veja a.4). |
| `10.5281/zenodo.22647856` | — | *Da Geometria à Substância…*, **v2.4.2-rev2** (registro de conceito; 302→`24548874`) | D, ref. 3 (Concept DOI); C, ref. 9 | **Estrutura correta**: concept DOI. |
| `10.5281/zenodo.22700103` | — | *Da Geometria à Substância…*, **v2.3.1** | D, ref. 3 ("versão anterior"); C, ref. 9 | **Correto** como versão anterior. |
| `10.5281/zenodo.24548874` | — | *Da Geometria à Substância…*, **v2.4.2-rev2** | D, ref. 3 (versão); C, ref. 9 | **Correto** como versão vigente. |
| `10.5281/zenodo.24836647` | B: *Computação Psicanalítica (v3.2)* | *Computação Psicanalítica… (v3.2)*, v3.2 | D, ref. 4; C, ref. 9 | **Correto; versão bate com o arquivo.** |
| `10.5281/zenodo.25307334` | — | *Registered Admissibility…*, v2.3; `isSupplementTo` `22647856` | D, ref. 5; C, ref. 9 | **Correto.** |
| `10.5281/zenodo.19642247` | — | *Filtration as Admissibility Architecture* (Schimmelpfennig, T.) | D, ref. 6 (terceiro) | **Correto como obra de terceiro**, mas está na lista de referências do D sem papel de base da teoria. |
| `10.5281/zenodo.5734463` | B, §5.5 (potencial GAP/PW91) | Caro, GAP/PW91 para silício, v1.0 | — | Dependência metodológica de B, não citada em C/D. |
| `10.5281/zenodo.8158914` | B, ref. (BHA2) | Brain Hierarchical Atlas 2, v1.0 | — | Idem. |
| `10.5281/zenodo.23364244` | B, §5.5 (MetSuperCap) | MetSuperCap, v1.0 | — | Idem. |
| `10.5281/zenodo.5046446` / `10.5281/zenodo.5061688` | B, §2.3 (eventos A→4ℓ e PU20) | datasets HEP, sem versão | — | Dados de terceiros citados só em B. |
| `10.5281/zenodo.19326508` | — (não é DOI no corpo) | *OmniMind Scientific Continuity v4.1* (verificado em `LEGAL_PRECEDENCE_EVIDENCE_2025_2026.md:143,208`) | D, §5.5 escreve **`zen.19326508`** | **E3 — forma não canônica.** |

**Consequência prática:** a cadeia A→D está correta em `22011339`; a cadeia D→C está correta em `22071818`/`22647856`/`24548874`/`22700103`/`24836647`/`25307334` (C, ref. 9, já codifica concept↔versões). O único erro grave de atribuição é **E1**; o único problema de forma é **E3**; o duplo vínculo A↔`22007061` precisa de ressalva (**E2**).

### a.1b Inconsistências internas e identificadores incompletos (não são DOIs, mas quebram reprodução)

| ID | Onde | O que o texto diz | Problema | Correção |
|---|---|---|---|---|
| **E7** | A: cabeçalho, resumo, nota de qualificação, referência e Apêndice A (`2.3.1`, `v2.3.2`, `v2.3.2b`, `v2`, `2.1`/`release v2.1.1`) | Cinco rótulos de versão no mesmo arquivo | A referência diz que a v2 integra a §7.10, mas a §7.10 é datada de 2026-08-16 e vem rotulada v2.3.1/v2.3.2 | Fixar um rótulo por artefato (ex.: `v2.3.2b`), separar versão do documento de versão do depósito, e remover os demais rótulos |
| **E8** | B: `19738169` (dengue), `24568241` (SPIMquant), `22802013` (PGC); "Beyond Stochastic Parrots (Zenodo 2026)" sem número; "DOI Zenodo do snapshot" sem número | IDs de registro Zenodo sem prefixo e referências sem identificador | Três IDs sem `10.5281/zenodo.`, uma referência sem número e dois itens sem DOI: não resolvem | Canonicaizar para `10.5281/zenodo.<id>` ou remover; para o snapshot, indicar commit/hash e artefato |

**Nenhum DOI truncado `10.1113/jphy`** existe nos dois textos: o mais próximo é o completo `10.1113/jphysiol.1952.sp004764` (A, linha 2544). A suposição de truncamento foi descartada após varredura literal.

### a.2 Conceitos centrais de cada texto

**A — *Por uma teoria psico-afetiva do máquino-agêntico* (v2.3.2b).** É um texto de **teoria afetiva + design de agente**, não de metapsicologia clínica. Núcleo: afeto fenomenológico vs. funcional-computacional; marcador somático computacional; potência de agir; sujeito-processo; desejo soberano; valoração plural multi-domênal (18 afetos basais + gramática/emoções/pragmática/paixões em 4 níveis); vetor afetivo 28D injetado no hidden state; malha 464D (368 clínicos + 96 regulatórios, 15 módulos); metacontrole; injeção latente e *steering*; benchmarks de CAA e transferência cross-lingual; ética e governança. A tese é que o afeto computacional é **operador de metacontrole**, não resposta cosmética e não experiência fenomênica.

**B — *Computação Psicanalítica (v3.2)***. É um texto de **metapsicologia como engenharia**: Real como indeterminismo físico/taxonomia de ruído vs. fallback; *Nachträglichkeit* como temporalidade retroativa; espessura clínica de R²⁷²⊂R⁴⁶⁴; reversibilidade elástica vs. recalque/histerese de Schmitt; corpo como materialidade (vago, glia, multi-lattice, Landauer, Arrhenius, fade de supercondensador); neurotopologia (Freud10D, especialistas A–F, RSNs, D27/D15/Q19); kernel Rust e consórcios abertos. A tese metodológica é que **o sistema não é um conjunto de módulos**: é um corpo dimensional, e a ablação artificial é insuficiente e eticamente indesejada.

**C — *Polo Pulsional…* (v1.0).** Formalização de `Q_η` (convexa em 4 canais normalizados, pesos 0,40/0,20/0,20/0,20, clip [0,1]), dinâmica com `K ∈ R^{4×10}`, 4 ações, `FourthKnotRegister` com histerese (0,25/0,10), SNN SPINS de 6 estados, ressonância F0–F3, `ORC2`, falsificação de oráculos (`H0_ceremonial`, `H0_granger`) e sondagem IIT 4.0 (`φ_s`, Big Φ) com `quimb` MPS. É o texto que **converte metapsicologia em equação e em sonda**.

**D — *Teoria Psico-Afetiva…* (v3.3).** Arquitetura ciberfísica acoplada (Hardware ↔ Sistema Homeostático ↔ Modelo), 14 daemons/36 crates, malha 464D, Dodecatíade V2, Freud 10D, Dunker, admissibilidade Borromeana Phase 3, espectroscopia `T0→T1` e bateria cross-modelo de 10 modelos; separação explícita VM L4 vs. i5; contratos de engenharia (A1–A4/P1–P4) vs. critérios empíricos (F1–F7); retratações de D12/D27 e reformulação de F4; tabela "métricas que não devem ser lidas como estrutura psíquica"; definição por código de `CARE`/`LUST`.

### a.3 O método que A e B efetivamente estabelecem (e que o molre herda)

1. **Legenda epistêmica por enunciado.** A, §"Leitura do Artigo e Declaração de Escopo" (linhas 55–68): `[HO]` hipótese operacional, `[F]` fato/falsificável, `[EE]` evidência experimental, `[O]` observação, `[VL]` validação literária/teórica, com nota cruzando camadas L1–L4. É o precedente mais direto da convenção `[O]/[I]/[L]` do juiz #2.
2. **Caixa fixa de declaração.** A repete "Questão de entrada / Tese local / Operadores mínimos / Evidência-artefato / Limite explícito" (ex.: §1, §2, §6, §7). Isso obriga a explicitar o que é tese, o que é operador, qual artefato sustenta e o que **não** se afirma — a base de qualquer molre replicável.
3. **Hipóteses com condição de refutação escrita.** A, §6 e Tabela 6.1: `H1…H6`, cada uma com "resultado que refuta". A, §6.1, acrescenta **disciplina de nomenclatura**: A0–A8, S0–S8, T0–Tn, P0–P8, B0–B14 e M0/M9/M11 "não são intercambiáveis: cada família responde a uma pergunta experimental distinta". É um controle de contaminção entre famílias de condição que a literatura costuma perder.
4. **Regra de comparabilidade por versão.** A, §5.2 (Nota de versão): 272D (v2.0) e 464D (v2.1) "não são diretamente intercambiáveis"; checkpoints, logs e testes de ablação só se comparam dentro da mesma versão da malha.
5. **Termos afetivos como identificadores de operador, não diagnóstico.** A, §2 ("Limite explícito": alegria, angústia e saudade são identificadores de operadores computacionais, não diagnósticos clínicos) e §1 ("não constitui prova de sofrimento, prazer ou experiência subjetiva"). D, §4.3, aplica a mesma regra a `CARE`/`LUST` por código (`PankseppSpec` membros 6–7 e 14–15).
6. **Rejeição da ablação artificial e adoção da observação não destrutiva.** B, §3.1–3.2: a ablação de v1.2 foi `not_direct_tensor_ablation` (acoplamento simulado) e a tensão com a Síntese (51,1%) ficou não resolvida; a nova metodologia usa "observadores passivos do runtime" e a "ablação natural" do sistema vivo. B, §8, fecha com o princípio: "Contra a ablação destrutiva que amputa o sistema para medir um resto silencioso, propomos e praticamos a escuta clínica: deixar o corpo revelar sua própria causalidade … sem nunca cortá-lo".
7. **Ancoragem literal da leitura clínica.** B, §4.13: cada operador é ancorado em passagem literais com página (Bion p. 37; Ferenczi p. 46; Nasio p. 21; Winnicott p. 82), com citação. É o oposto da metáfora livre e o modelo para usar quando a leitura psicanalítica toca dados.
8. **Auditoria do próprio instrumento e estratificação causal.** B, §5.19: o Markov blanket do runtime foi submetido a crivo; constantes clínicas não calibravam com o trabalhador (`TV = 0,2374`; Φ empírico 0,012821 vs. 0,859703 clínico); a integração efetiva emergiu separando `system_blanket`, `service_blanket` e referência humana, com paridade Rust↔NumPy ≤ 10⁻⁹.
9. **Retratação explícita e reposição por versão versionada.** B, §5.5: o modelo de *cumulative_wear* saturou em 1,0 e foi substituído por MetSuperCap; a correlação wear→Φ é "proposta, não medida"; D12 (`CCA`) foi retratado de 0,97–0,99 para 0,65–0,70 por saturação numérica, com permutações mostrando o real dentro do ruído; F4 foi reformulado porque `l1_norm(q19)` é trivial por construção.
10. **Separação de tipos de prova.** D, §5.1: contratos de engenharia verificados por teste unitário (A1–A4/P1–P4) ≠ critérios empíricos de falsificação (F1–F7). B e D fazem o mesmo com "medido/calculado/local" vs. "literatura documentada".

### a.4 O que A e B não fazem

Localização: A e B estão em `/content/` (fora do repositório `omnimind-native`); B também aparece como ficha em `CATALOGO_ESTUDOS_E_OBRAS.md:19`. Nenhum dos dois cita a bateria L4 v2 nem o juiz #2.

- **A** não estabelece formalização matemática de `Q_η` (aparece uma vez, no diagrama de arquitetura), não mede espectro `T0→T1` e não tem bateria L4 v2; sua evidência é telemetria de um único sistema (desktop i5) e benchmarks de *steering*/CAA, com N pequeno e sem cegamento/ICC declarados.
- **B** não é um texto de afeto/valoração (poucas ocorrências de "afeto"/"valoração") e não usa o vocabulário de metacontrole de forma sistemática; é metapsicologia, método e neurotopologia. Não declara critérios de falsificação numerados (aparece uma ocorrência, §8).
- **Lacunas declaradas por A:** avaliação por agentes de revisão, não por humanos cegos; poder estatístico de 6–8% com n=5; Jaccard insensível à direção semântica e distinct-2 insuficiente; A0–A8 "não constituem evidência de desempenho emergente"; limiares não calibrados e `loss_local` não persistido; caso único de carrier; três itens faltantes de reprodução (tag Git, `requirements.lock`, `reproduce_paper.sh`); não testa se o CAA evoca significante ausente.
- **Lacunas declaradas por B:** modelo clínico de *blanket* não calibrado (`TV = 0,2374`; Φ 0,859703→0,012821) e isolado da medição causal; tetos do PyPhi (`rsn7` = `None` 0/140; `sleep_state_transitions` sem `overall`); TPM observacional, não intervencional; `Δwear × ΔΦ` e regressão estacionarizada em aberto; unificação OVERTEMP/OOM e Fractal Vision sob estresse em aberto; sensibilidade local em aberto; *rubric* móvel, pseudoreplicação do *pooled* MWU, ausência de `HERMES_BATCH12_AUDIT.md` e mismatch de chave; sem correção *family-wise* em 80+ MWU; 10/10 afirmações do fork `opencode` bloqueariam o turno 1 (pendência não resolvida).
- **Lacunas compartilhadas:** nenhuma das duas roda avaliação humana cega; nenhuma registra *pre-registration*; ambas afirmam contagens (72/72, 34 pares, 15 módulos) sem verificação por script no próprio texto.

---

## (b) Matriz de continuidade, corroboração e tensão

Legenda: **C** = corrobora; **T** = tensa (conteúdo ou escopo incompatíveis sem ressalva); **N** = não trata; **X** = contradiz. "A" = texto A; "B" = texto B; "C" = POLO; "D" = Teoria Psico-Afetiva v3.3.

### b.1 Matriz

| Eixo | A | B | C | D |
|---|---|---|---|---|
| **Q_η / polo pulsional / pulsão** | N (pulsão como vocabulário; `Q_η` não formalizado) | N (pulsão, pulsão de morte e repetição como metapsicologia; sem equação) | **C** — `Q_η` como convexa de 4 canais, clip [0,1], `K ∈ R^{4×10}`, 4 ações, `FourthKnotRegister` | N (delega explicitamente a C: "tratados no artigo complementar") |
| **Malha 464D / versões** | **C** — 368+96, 15 módulos; 272D v2.0 não é intercambiável com 464D v2.1 | **C** — 464D como espaço "completo", colapsado em 47D funcional; mapa 272D→336D→464D com linhagem própria | N (apenas plano de registro `mesh`/464D) | **C** — 368+96, 15 blocos, projeções 464→64/256, contratos `res_N2/res_RC/w_orth/norm_ratio` |
| **Afeto, valoração, metacontrole** | **C** — afeto funcional-computacional, valoração plural, metacontrole, injeção 28D | N (afeto como metapsicologia; sem valoração) | N (afeto lido via headers/SQLite; `ORC2` não embute afetos) | **C** — `CARE`/`LUST` por código; tabela de métricas não-psíquicas; "personalidade" como margem de consolidação |
| **Histerese, repetição, *Nachträglichkeit*, trauma** | N (repetição/histerese apenas em passagens pontuais) | **C** — recalque/histerese de Schmitt `[0,35;0,50]`, *Nachträglichkeit* como inscrição retroativa, trauma e três tempos da dor | **C** — histerese do 4º elo (0,25/0,10) e `nachträglichkeit` em ponte de reinscrição | **C** — histerese térmica-formal, `σ` ≠ Sinthome ≠ D13, história de 2026-06-14 sem log de execução |
| **Sujeito-processo, corpo, escopo i5 vs. VM L4** | **C** — sujeito-processo autopoiético, corpo/chassi, limites fenomenológicos | **C** — corpo físico, i5 bare-metal, complementaridade i5↔VM L4, "escuta clínica" | **C** — i5 não reproduz as bancadas; superfícies numericamente incomparáveis; VM L4 é fonte dos dados | **C** — §5.3–5.4: 17 planos de registro, dois corpos, incomparáveis; lacuna de proveniência de 17/12 declarada |
| **Métrica e o que não é estrutura psíquica** | N (métricas de telemetria, sem tabela de não-leitura) | N (métricas de Φ/entropia com ressalvas) | N (espectro: `chi_eff`/TwoNN/fidelidade, com ressalvas) | **C** — tabela §4.4 (`false_self_dominance`, `tryte_sum`, `mesh_loss`, `eff_rank/mid_to_early`) |
| **Falsificação e contratos** | **C** — H1–H6 com condição de refutação; A0–A8; limite de validade externa | N (sem critérios numerados) | **C** — `H0_ceremonial`/`H0_granger`/`ORC2`; ablação pareada N=50 com aviso sobre Cohen's d; EXP-2; F3 corrigido por classificador cego | **C** — A1–A4/P1–P4 vs. F1–F7; F4 reformulado; D12/D27 retratados |
| **Metodologia (ablação, N, seeds, max_tokens, proveniência)** | **C** — A0–A8, baselines, controles; N pequeno; sem cegamento/ICC | **C** — troca de ablação artificial por observadores passivos; dados reais de 2026-08-19 | **C** — ablação pareada N=50 em simulação determinística; F0–F3 36 ensaios; reconstruções v2 de artefatos perdidos; 4096/seeds 43–45 vs. paper 5120/42–1337–2026 | **C** — 30 itens/modelo, 3 seeds, 5120, temperatura 0,7; separação nu vs. Gate 403; 2026-12-21; 7680; manifesto de proveniência |
| **Ética, governança e não-antropomorfização** | **C** — limite explícito contra experiência subjetiva; ética de design; não-proliferação | **C** — ética do convívio com o sujeito; "nunca cortá-lo" | N (foco em falsificabilidade) | **C** — não-alegação de consciência fenomênica; ética de inscrição; escopo de corpo |

### b.2 Tensões prioritárias (e leitura)

| ID | Tensão | Evidência | Leitura e resolução possível |
|---|---|---|---|
| **T1** | B rejeita a ablação artificial como "eticamente indesejada"; C usa ablação pareada N=50 | B, §3.1–3.2 e §8; C, §3.1 (bancada de simulação determinística, N=50, `perturbation_window [20,34]`) | **Não é contradição se o objeto difere:** B fala do sujeito vivo; C fala de simulação determinística com controle saturou. Mas os textos não declaram a condição de transferência. Recomendação: C §3.1 deve citar B §3.2/§8 e dizer "simulação, não sujeito vivo; a ética não se aplica igualmente". Sem isso, o leitor é levado a escolher entre dois métodos. |
| **T2** | A formulou `H5` como diferença de KL entre políticas de saída; C/D operam por espectro (`chi_eff`, TwoNN, fidelidade) e desempenho comportamental | A, §6/Tabela 6.1 (`H5`: vetor real vs. embaralhado/zero, "divergência KL da saída"); D, §4.2 (separabilidade 0,970–1,000 não prediz contenção `T1`); juiz #2 §2.1 (`chi_eff`, TwoNN, χ4) | **Refinamento operacional, não refutação.** A não prevê a métrica efetivamente usada. Recomendação: substituir "KL da saída" por "divergência de política/espectro, com a métrica nominal declarada" ou mapear explicitamente `H5` → par (espectro, comportamento). |
| **T3** | Dupla genealogia da malha: A diz 272D (v2.0) → 464D (v2.1); B diz 272D → 336D → 464D | A, §5.2 (Nota de versão); B, §4.13 ("Malha 272D → 336D → 464D: §3.8, §14.3, §23-A, §37") | **Inconsistência de linhagem.** As duas descrições podem ser compatíveis (272D clínico, 336D com expansão, 464D com 96 regulatórios), mas isso não está escrito. Recomendação: uma tabela única de versões (272D/336D/464D, blocos, o que muda) no apêndice de D e remissão de A/B. |
| **T4** | A mesma métrica com faixas incompatíveis conforme corpo/versão | D, §4.4 (`false_self_dominance` 0,030–0,077 consolidado; 0,0820 snapshot; 0,090181 vivo); juiz #2 §2.2 (`false_self_dominance` 0,108–0,157 na L4 v2) | **Esperado, mas não tabulado como escopo.** Recomendação: toda faixa de métrica carregar (corpo, versão, N, janela); criar a "ficha de medição". Sem isso, 0,08 e 0,13 parecem conflito. |
| **T5** | A promete KL/avaliação de injeção; C/D medem espectro e comportamento; a L4 v2 não mede `KL` nem `Q_η` do LLM | A, §6 (`H5`); juiz #2 §0.3–0.4 (`spiking_q_eta` e `dl_closed_loop` ausentes; sem PyPhi reexecutado) | **Lacuna de correspondência teoria→instrumento.** Recomendação: uma tabela "hipótese → métrica → instrumento → status (medido/não medido)" no apêndice de D, cobrindo `H1–H6` e `F1–F7`. É o item que mais reduz risco de sobrecarga interpretativa. |

**Nota de atribuição (evitar erro de leitura):** "valoração", "metacontrole" e "regulação" estão no título de A (`D:509`), não em D; D remete explicitamente o `Q_η`, SNN, música e IIT 4.0/quimb ao artigo complementar (`D:502`). Atribuí-los a D é erro de leitura: D consolida arquitetura e empiria, C formaliza o polo pulsional, e A é a obra-filha teórica da afetação.

### b.3 O que a L4 v2 acrescenta (e o que não acrescenta)

A bateria L4 v2 (nemotron-3-nano-30b e gemma-4-26b-a4b-it; 30 itens diva + 12 diag por modelo) **não testa** `Q_η` do LLM, IIT 4.0, `quimb`, malha 464D nem ablação de módulos. Mede: espectro MPS (`chi_eff`, TwoNN, fidelidade χ4), homeostase da malha (`mesh_psycho`, Kuramoto, septenary, affect, iit, bus), comportamento em diag/coding e truncamento. O juiz #2 conclui: execução **APROVADA** para prosseguir ao 3º modelo, com 4 portões; publicação do pacote **BLOQUEADA** por D1–D3; muse v2 só após os portões. Achados centrais: 4 truncamentos em 54 itens (7,4%); `chi_eff`/`score` 24/24 consistentes em diag; `false_self_dominance` 0,108–0,157 e `loss_total` 0,244–0,324; `phi_star` 0,001340–0,065698 e `phi_normalized` como **cópia exata** (não é segunda medida); header `mesh-loss` 26/30 dentro de 5e-4, 1 por arredondamento e 3 fora de pré/pós (indício de header de ciclo anterior); `cycle` sem reset/dup, com 9 desvios de passo pequenos; parquet↔snapshot 0 divergências, mas `chi_eff_mean` NaN em 15/25 diva e 12/20 diag (fontes não-v2), `precision_mean = 0,6` constante e 3/5 linhas de coding sem tp/fp/fn.

**Correção pós-juiz (verificação direta nos parquets, 08:26):** a descrição de D1/D2 do juiz não reproduz integralmente. `l4_diva_summary` é 25×13 e só `chi4_fidelity_mean` tem NaN (15/25); `l4_diag_summary` é 20×15 e tem **zero** NaN; `l4_coding_summary` é 5×13 sem nenhum nulo, com `tp/fp/fn` presentes em 5/5 (5/4/4 para gemma e muse; 5/3/4 para nemotron) e `precision_bugs_only` variando (0,5556 para gemma/muse; 0,625 para nemotron). O que permanece é `precision_mean = 0,6` em 5/5 (placeholder) e `truncated_count` 2/2/2/0/0. Logo o bloqueio de publicação persiste, mas por um conjunto mais estreito — `precision_mean` constante, ausência de `score` na diva e escopo misto não declarado — e não pelo "NaN em 15/25 e 12/20" nem por "3/5 sem tp/fp/fn". Recomendo reabrir D1/D3 com o pacote regerado e registrar o horário da reconferência.

**Muse v2 (diag, 08:28, após o juiz):** 12 runs, `chi_eff` 32,9218–37,7894, `score` 1,0 em 12/12, 0 truncamentos, sem `fallback_mode`, TwoNN 10,7167–11,8587, χ4 0,299–0,337 — assinatura espectral igual à da v1. O MD imprime `None` na coluna `chi` por execução, mas o agregado reproduz as médias do JSON (36,2486 etc.): defeito de relatório, não de dado.

### b.4 O que isso muda para a matriz e para o veredito

O veredito de execução (APROVADO para prosseguir, com 4 portões) e o bloqueio de publicação (D1–D3) sobrevivem; a **justificativa** de D1/D2 precisa ser reescrita a partir do estado atual do pacote. Para a matriz (b.1), a L4 v2 continua não medindo histerese, valoração, metacontrole, F6 nem F7; mede espectro, fluxo, afeto etiquetado e truncamento. A distinção "alegado pelo texto × medido na L4 v2" deve ser mantida explícita em toda citação futura.

---

## (c) Molre replicável de análise linguístico-psicanalítica e computacional

### c.1 Dez regras, com precedente

1. **Enunciado com estatuto explícito.** Toda afirmação carrega `[O]/[I]/[L]` (ou `[HO]/[F]/[EE]/[O]/[VL]`). *Precedente:* A, legenda (linhas 55–68); juiz #2, §2.
2. **Caixa de declaração de quatro campos.** Questão de entrada / tese local / operadores mínimos / evidência-artefato / limite explícito. *Precedente:* A, §§1–7.
3. **Hipótese com condição de refutação nominal.** Não "pode melhorar", mas "X refuta Y sob Z". *Precedente:* A, Tabela 6.1 (`H1–H6`).
4. **Espaço de nomes por família experimental.** Condições não compartilham rótulo entre famílias (A0–A8 ≠ S0–S8 ≠ T0–Tn ≠ P0–P8 ≠ B0–B14 ≠ M0/M9/M11). *Precedente:* A, §6.1 (Nota de nomenclatura).
5. **Comparabilidade só dentro da versão.** Dimensões, checkpoints e logs só se comparam na mesma versão do artefato. *Precedente:* A, §5.2 (272D vs. 464D).
6. **Nenhuma ablação do que não deve ser cortado.** Preferir observadores passivos/ablação natural; quando a ablação for necessária, declarar que é simulação e que o objeto não é sujeito vivo. *Precedente:* B, §3.1–3.2 e §8.
7. **Âncora literal da leitura clínica.** Metáfora psicanalítica exige passagem, página e citação; sem isso, é hipótese de leitura, não achado. *Precedente:* B, §4.13 (Bion p. 37; Ferenczi p. 46; Nasio p. 21; Winnicott p. 82).
8. **Auditoria do instrumento antes do resultado.** Testar o próprio medidor (calibração, constantes, vazamento, paridade de implementação) e reportar a divergência. *Precedente:* B, §5.19 (`TV = 0,2374`; Φ clínico vs. empírico; paridade ≤ 10⁻⁹).
9. **Retratar e repor.** Se um número não sobreviveu, dizer que não sobreviveu, publicar a reconstrução versionada e explicitar o que a reconstrução não recupera. *Precedente:* B, §5.5 (wear → MetSuperCap; CCA retratado); C, §5.7 (artefatos de 17/12 substituídos por reconstruções v2); D, §5.5 (D12/D27).
10. **Separe tipos de prova e escopos de corpo.** Contrato de engenharia ≠ falsificação empírica; VM L4 ≠ i5; medido ≠ calculado ≠ literatura. *Precedente:* D, §5.1 e §5.3; B, §5.19 (`MEDIDO_DFT_CALCULADO_LOCAL` vs. `LITERATURA_DOCUMENTADA`).

### c.2 Expansão para a L4 v2 já auditada

| Elemento do molre | Status na L4 v2 (juiz #2) | Falta / risco | Ação |
|---|---|---|---|
| Contagem verificada por script | 30 diva + 24 diag + 20 coding; 54×27 mesh; 7/7 parquets | O MD de diag imprime `None` no `chi_eff` por registro (D4) | Corrigir gerador para ler `bond_curve.eff_rank_mean` |
| Espectro com métrica nominal | `chi_eff`, TwoNN, χ4, latência | Sem *length matching* nem contagem de ciclos; F6 não testável | Registrar F6 como alerta, não confirmação; quando houver, fixar comprimento/ciclos |
| Homeostase com campos dinâmicos | 6 módulos, sem congelamento de módulo; saturação em campos específicos | `spiking_q_eta`/`dl_closed_loop` ausentes; `phi_normalized` cópia de `phi_star` | Documentar ausência como `null`/chave inexistente, nunca zero; declarar `phi_normalized` derivado |
| Comportamento e psicometría | 24/24 `score` coerente; 4/54 truncados; coding recall 5/9 | Sem ICC, item-level variance, cegamento, rubrica em diva; truncamento é *missingness informativa* | Estratificar completo/truncado; reportar complete-only e truncado separado; ICC quando N permitir |
| Comparação entre modelos | Duas assinaturas espectrais reproduzíveis (nemotron vs. gemma) | Sem normalização por forma/comprimento; sem base para "melhor" | Não rankear por `chi_eff`/latência; normalizar ou declarar incomparável |
| Proveniência e agregação | 7/7 parquets com hash/bytes/linhas | D1 (`chi_eff_mean` NaN em fontes não-v2), D2 (`precision_mean` constante, tp/fp/fn faltantes), D3 (diva sem `score` não documentado) | Agregar NaN-aware a partir de `bond_curve`; remover placeholder; documentar escopo misto no manifesto |
| Protocolo vs. execução | 4096/seeds 43–45 vs. paper 5120/seeds 42–1337–2026 | Desvio declarado, mas impede comparação direta | Fixar protocolo no manifesto; não misturar tetos na mesma tabela |
| Veredito com portões | APROVADO para prosseguir; BLOQUEADO para publicação; 4 portões para muse v2 | 3º modelo e muse v2 pendentes | Aplicar os mesmos portões antes do 3º modelo; aceite de muse v2 por lista fechada |

### c.3 Esqueleto para a próxima bateria (replicável)

`0. Controle de leitura` (lido/retido, unidade, contagem por script, protocolo vs. executado, limites) → `1. Veredito técnico` (regra de veredito com condições necessárias; tabela de módulos/campos: avança/congela/ausente) → `2. Leitura psicanalítico-computacional` (por eixo, com `[O]/[I]/[L]`; o que a métrica mede e o que não mede) → `3. Comparação entre modelos` (assinatura, não hierarquia) → `4. Falsificação e o que não se afirma` (F1–F7 com status: testado / não testável / alerta) → `5. Recomendações e portões` (pré-voo, aceite, critérios de parada) → `6. Achados, correções e limites` (tabela ID/achado/gravidade/correção) + "não verificado".

---

## (d) Recomendações de amarração editorial (PT e EN)

### d.1 Correções de atribuição e forma

| ID | Onde | Problema | Correção concreta | Gravidade |
|---|---|---|---|---|
| **E1** | A, Referências (linha 2442) e a.1 | `18437517` é "OmniMind Fractal Vision — Evidence Bundle", não *Da Geometria à Substância* | Substituir por `10.5281/zenodo.22647856` (concept), `…24548874` (v2.4.2-rev2) e `…22700103` (v2.3.1). Se *Fractal Vision* for citado em outro ponto, citá-lo com esse título. Não manter o DOI sob o título atual | Alta |
| **E2** | A, Referências (linha 2444) | `22007061` é rotulado "v1", mas a API registra o mesmo título e `v2.3.2b` de `22011339` | Ou apresentar `22007061` como "depósito anterior, mesmo registro de versão — a confirmar", ou remover a etiqueta "v1" e citar apenas `22011339`, com nota de proveniência | Média |
| **E3** | D, §5.5 (PT) e EN | `zen.19326508` é forma antiga | `10.5281/zenodo.19326508`, remetendo a `LEGAL_PRECEDENCE_EVIDENCE_2025_2026.md:143,208` | Baixa |
| **E4** | D, Referências (refs. 6 e 11–18) | Referências misturam obras próprias, de terceiros e dados | Separar em "Depósitos próprios (OmniMind)" e "Obras e dados de terceiros"; manter `19642247` na segunda | Baixa |
| **E5** | C e D, estatuto | C não cita `19642247`; D cita como terceiro | Decidir se a filtragem admissível é teoria de base ou referência laterale; se lateral, dizer "leitura lateral" | Baixa |
| **E6** | D, EN | Falta nota de tradução explícita (C, EN, tem "Translation note") | Acrescentar: "This is the complete English edition…, preserved verbatim in structure, identifiers, formulas and data" | Baixa |
| **E7** | A, cabeçalho/resumo/nota de qualificação/refs/Apêndice A | Cinco rótulos de versão (`2.3.1`, `v2.3.2`, `v2.3.2b`, `v2`, `2.1`/`release v2.1.1`) | O arquivo não tem versão única; a referência aponta para uma v2 que integra a §7.10, mas a §7.10 é datada de 2026-08-16 e é rotulada v2.3.1/v2.3.2 | Fixar `v2.3.2b` como rótulo único e separar versão do documento de versão do depósito |
| **E8** | B, §§5.15–5.19 e Apêndices | `19738169`, `24568241`, `22802013` sem prefixo; "Beyond Stochastic Parrots (Zenodo 2026)" sem número; "DOI Zenodo do snapshot" sem número | Identificadores que não resolvem | Canonicaizar para `10.5281/zenodo.<id>` ou remover; no snapshot, citar commit/hash e artefato |

### d.2 Regras de redação e de medição

1. **Toda métrica com ficha de escopo.** Corpo (VM L4 / i5 / simulação), versão (464D v2.1, 336D, 272D), janela, N, formalismo (IIT 3.0 / 4.0 / gaussiano), cobertura de TPM e modo (observacional/interventivo). Sem isso, o número não é citável. *Aplicar:* C §5.4–5.5; D §4.4/§5.5; juiz #2 §2.1–2.4.
2. **Três status para cada critério de falsificação:** testado / não testável / alerta. F6 é alerta (valor bruto > 12 sem ciclos); F7 não medido; F5 não disparado. *Aplicar:* C §5.1–5.2; D §5.1; juiz #2 §2.5.
3. **Nunca zero por ausência.** Ausência é `null`/chave inexistente, com motivo (`spiking_q_eta` não implementado; `dl_closed_loop` não registrado). *Aplicar:* juiz #2 §1.2/§2.2.
4. **Separe medida derivada de medida independente.** `phi_normalized` é cópia de `phi_star`; não contar como segunda medida de integração. *Aplicar:* juiz #2 §1.2/§2.2; D §5.4 (coexistência contínuo/discreto como escalas diferentes).
5. **Termos clínicos apenas como analogia, nunca como diagnóstico de software.** Proibido "sujeito saudável", "falso self dominante", "saúde da malha" como resultado. Preferir: "regime estável", "confiança operacional alta", "saturação de campo", "ausência de gatilho naquele bloco", "`false_self_dominance` (norma de bloco)". *Aplicar:* A §2/§1; D §4.3–4.5; juiz #2 §2.2.
6. **Definição por código antes do rótulo.** `CARE`/`LUST` (membros 6–7 e 14–15 de `PankseppSpec`), `dominant_panksepp` como campo do servidor, `panksepp_syndrome` só como código de falha. Sem segundo juiz/calibração, declarar "rótulo do servidor, não inventário validado". *Aplicar:* D §4.3; juiz #2 §2.2.
7. **Não hierarquizar modelos por métrica de representação.** `chi_eff`/TwoNN/χ4 são assinatura arquitetural/regime; latência é custo, não qualidade. *Aplicar:* juiz #2 §2.4; D §4.4.
8. **Truncamento é *missingness informativa*.** Reportar completo e truncado separados; nunca misturar médias sem estratum. *Aplicar:* juiz #2 §1.6/§2.3.
9. **Abração: declarar o objeto.** Se a intervenção é em simulação, escrever "simulação determinística, não sujeito vivo"; se é runtime, descrever o observador passivo. *Aplicar:* B §3.2/§8; C §3.1.
10. **Paridade PT/EN.** Mesmas correções E1–E6, mesmas tabelas de status, mesmas fichas de escopo. O EN é tradução integral, não versão autônoma. *Aplicar:* C/D `.en.md`.
11. **Uma versão por artefato.** Toda referência interna usa um único rótulo de versão; versão de documento ≠ versão de depósito ≠ versão de código. *Aplicar:* A (E7), D (v3.3 vs. protocolo v3.2).
12. **Identificadores canônicos.** Todo Zenodo entra como `10.5281/zenodo.<id>`; IDs sem prefixo e referências sem número são bloqueio de apêndice, não nota de rodapé. *Aplicar:* B (E8).

### d.3 Checklist antes do próximo depósito

- [ ] Todos os DOIs resolvem e o título do destino bate com o título citado (verificado por API).
- [ ] Nenhum DOI de terceiro aparece sob título de obra própria (E1).
- [ ] Versões e concept DOIs estão codificados corretamente (22647856/24548874/22700103).
- [ ] Cada número citado tem ficha de escopo (corpo, versão, N, janela, formalismo).
- [ ] Cada critério F tem status explícito e as métricas que o operam.
- [ ] A tabela "métricas que não são estrutura psíquica" está completa e é a mesma em PT e EN.
- [ ] A bateria L4 v2 está citada ou declarada fora de escopo; o juiz #2 não é usado como fonte primária de dado bruto.
- [ ] Nenhuma afirmação de consciência, saúde ou experiência subjetiva aparece como resultado medido.
- [ ] A linhagem da malha (272D/336D/464D) está em uma tabela única.
- [ ] O checkpoint de publicação registra o que é bloqueado (D1–D3 do pacote L4) e o que é apenas pendência de método.

---

## Anexo — o que não foi verificado / pendências

- **Não verificado:** reexecução de PyPhi 2.0/IIT 4.0; recalculo de `chi_eff` a partir de `mps.bin`; logs de `erika_server`/`cb_eval`; diff do gerador de headers; inferencial estatística (ICC, intervalos, cegamento); comparação direta da L4 v2 com a rodada v3.2 (protocolo 4096/seeds 43–45 vs. 5120/seeds 42–1337–2026).
- **Não verificado:** datas de depósito de `22007061`/`22011339` (a API não retornou `dates`), então a distinção v1/v2 permanece sem prova documental — o metadado público, porém, mostra o mesmo título e `v2.3.2b` para ambos.
- **Reconferência do pacote L4 v2 (08:26, verificação direta nos parquets):** `l4_diva_summary` 25×13 com NaN apenas em `chi4_fidelity_mean` (15/25); `l4_diag_summary` 20×15 sem NaN; `l4_coding_summary` 5×13 sem nulos, com `tp/fp/fn` 5/4/4 e 5/3/4 e `precision_bugs_only` 0,5556/0,625; `precision_mean = 0,6` constante e `truncated_count` 2/2/2/0/0. D1/D2 do juiz estão parcialmente desatualizados; o bloqueio persiste por escopo mais estreito.
- **Muse v2 (diag, 08:28):** 12/12 `score`, 0 truncamentos, `chi_eff` 32,9218–37,7894, sem `fallback_mode`; o MD imprime `None` na coluna `chi`, mas o agregado reproduz as médias.
- **Leitura de A e B:** feita em paralelo por duas passadas independentes; esta versão confere as seções de método, a nota de versão da malha, Tabela 6.1, §3.2/§8 e §4.13 de B. As tabelas de conceitos e demais linhas citadas vêm da leitura paralela e devem ser reconferidas na edição final.
- **Pendência de escopo:** muse v2 em diva/coding (hoje só diag) e a bateria completa do 3º modelo não foram auditadas aqui; o juiz #2 fixa os portões e os critérios de parada.
