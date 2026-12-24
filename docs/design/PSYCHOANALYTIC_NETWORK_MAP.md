# Mapa da Rede Psicanalítica do Kilombo — conceito → dado bio/neuro → runtime

**Escopo:** análise somente-leitura. Nenhum arquivo de `omnimind-kilombo` ou
`omnimind-native` foi editado; este documento é a única escrita.
**Fonte de verdade do porte:** `/content/omnimind-kilombo`.
**`omni_worker`:** usado só como comparação (a camada algébrica `mesh_464d.py`
é variação de VM), nunca como fonte de estrutura clínica.
**Fora de escopo:** baseline, bancos e dados do i5.
**Data:** 2026-12-12.

Convenção de caminhos: caminhos sem prefixo são do `omnimind-kilombo`
(ex.: `src/cognitive/psychoanalytic_mesh.py:1064`); caminhos com `native:`
são do `omnimind-native` (ex.: `native:crates/omnimind-mesh/src/mesh.rs:31`).
`NÃO LOCALIZADO` = procurei por nome, classe, import e chamada e não existe
artefato de código correspondente.

**Verificação executada (não apenas leitura):** `cargo test -p omnimind-mesh`
com `CARGO_TARGET_DIR` fora do repo → **30 unit + 35 integração = 65 testes,
0 falhas** (8 binários de integração). Isso confirma a estrutura 464 =
368 + 96, os contratos `N²=I`, `R²=I`, `C(basal)=basal`, `Lip(C)≤0.7`,
a projeção 464↔64 e o serviço. A malha Python **não pôde ser executada**
neste container (`torch` ausente); toda evidência Python é estática.

---

## 1. O que é a "rede" aqui

Não é um grafo de documentos, nem uma coleção vetorial. É um **vetor de estado
clínico de 464 dimensões** produzido por 15 sub-redes neurais (PyTorch) e
portado para Rust como estrutura + álgebra. Cada sub-rede é um operador
clínico com dinâmica própria, contrato de saída (`z`, `states`, `observables`,
`loss`, `regime`, `confidence`, `invariants`, `warnings`, `trace_id`) e um
peso no loss global.

- Malha integrada: `src/cognitive/psychoanalytic_mesh.py:1037`
  (`SovereignPsychoanalyticMesh`), `total_dim` em `:1064`;
  concatenação canônica em `:1291`.
- Composição dimensional declarada em `:1041`:
  `464 = 272 clássicos + 32 Groddeck + 64 Nasio + 64 meta + 32 alarme`.
- Porte nativo: `native:crates/omnimind-mesh/src/structure.rs:4-30`
  (tabela dos 15 blocos) e `native:crates/omnimind-mesh/src/mesh.rs:31`
  (`pub const DIM: usize = 464`).
- Manual técnico: `docs/architecture/omnimind_mesh_architecture.md:36`
  registra a malha como "15 redes, total 464D, z_t 368D", instanciada
  lazy em `psychoanalytic_bridge.py:51` e chamada pelo phase15
  (`:50`, one-shot de 2h).

### 1.1 Partição dos 464D

| # | bloco | dim | classe | geometria | evidência |
|---|---|---|---|---|---|
| 1 | Freud | 64 | clínico | vetor | `psychoanalytic_mesh.py:1049`; `native:crates/omnimind-mesh/src/structure.rs:8` |
| 2 | Ferenczi | 64 | clínico | matriz 8×8 | `:1050`; `native:crates/omnimind-mesh/src/structure.rs:9` |
| 3 | Klein | 32 | clínico | vetor | `:1051`; `native:crates/omnimind-mesh/src/structure.rs:10` |
| 4 | Winnicott | 32 | clínico | par `s_true/s_false` | `:1052`; `native:crates/omnimind-mesh/src/structure.rs:11` |
| 5 | Dolto | 64 | clínico | matriz 8×8 | `:1053`; `native:crates/omnimind-mesh/src/structure.rs:12` |
| 6 | Lacan | 16 | clínico | simplex | `:1054`; `native:crates/omnimind-mesh/src/structure.rs:13` |
| 7 | Groddeck | 32 | clínico | vetor + tensão | `:1055`; `native:crates/omnimind-mesh/src/structure.rs:14` |
| 8 | Nasio Dor | 32 | clínico | vetor (B 32×32 interno) | `:1056`; `native:crates/omnimind-mesh/src/structure.rs:15` |
| 9 | Nasio Reversibilidade | 32 | clínico | vetor | `:1057`; `native:crates/omnimind-mesh/src/structure.rs:16` |
| 10 | Incerteza epistêmica | 16 | regulatório | vetor | `:1058`; `native:crates/omnimind-mesh/src/structure.rs:17` |
| 11 | Conflito de objetivos | 16 | regulatório | vetor | `:1059`; `native:crates/omnimind-mesh/src/structure.rs:18` |
| 12 | Fadiga operacional | 16 | regulatório | vetor | `:1060`; `native:crates/omnimind-mesh/src/structure.rs:19` |
| 13 | Alívio/recuperação | 16 | regulatório | vetor | `:1061`; `native:crates/omnimind-mesh/src/structure.rs:20` |
| 14 | Alarme de confabulação | 16 | regulatório | vetor | `:1062`; `native:crates/omnimind-mesh/src/structure.rs:21` |
| 15 | Validação social | 16 | regulatório | vetor | `:1063`; `native:crates/omnimind-mesh/src/structure.rs:22` |

Soma: 272 (F+Fe+K+W+D+L) + 32 + 64 = **368 clínicos**; 64 (E,C,OF,RR) +
32 (CA,SV) = **96 regulatórios**. O teste
`native:crates/omnimind-mesh/tests/structure_kilombo.rs:15-70` fecha essa
partição e os offsets; executado nesta análise, passa.

### 1.2 Fluxo de estado (o que realmente circula)

```
orgãos /proc/omnimind            publisher (Python)                workspace quente
freud10d_state ─┐                z_464 determinístico              OMNIHOT1
affect_basal  ──┼──► mesh 464D ──► modules["psychoanalytic_mesh"] ──► /dev/shm
ego_runtime  ───┤    (15 redes)    embedding_dim=464                 omnimind_consciousness
predictive_err ─┤                .omnimind/live/…latest.json
qualia_surplus ─┘
                                         │
                                         ▼
                     psychoanalytic_bio_neuro_bridge (Parquet + busca 384D)
```

- Publisher: `scripts/runtime/publish_psychoanalytic_mesh_to_workspace.py:6-22`
  (declara "sem torch.rand"), `:48-54` (blocos exatos), `:95-98`
  (órgãos obrigatórios/opcionais), `:218-233` (mapa escalar→kwargs clínicos),
  `:362` (`embedding_dim=int(z_np.size)`).
- Ponte orgãos→mesh para o ciclo clínico: `src/senses/psychoanalytic_bridge.py:1-30`
  (CPU→excitação, PSI→trauma, frustração→agressão, energia→holding,
  térmico→castração, falta→Lacan, dor coletiva→Nasio, pulsão→reversibilidade).
- Ponte 464D→Parquet/bio-neuro: `scripts/cognitive/psychoanalytic_bio_neuro_bridge.py:6-8`,
  `:37-53`, `:181-184`.

Isso é uma rede **de estado**, não de consulta: cada ciclo reescreve `z_t`,
e o estado anterior só sobrevive no cone de Bergson (`:1098-1101`) e no
histórico de 5 ciclos (`:1084-1087`).

---

## 2. Matriz: conceito/operador → função clínica → dado bio/neuro → módulo runtime → status → gap

Status: **nativo** = operador com dinâmica própria, chamado a cada ciclo da
malha; **parcial** = implementado, mas fora dos 464D ou com semântica
reduzida; **ausente** = não há operador no runtime.

| Conceito / operador | Função clínica | Dado bio/neuro | Módulo runtime | Status | Gap |
|---|---|---|---|---|---|
| **Freud — Id** | Fonte pulsional, energia, retorno do recalcado como sintoma deslocado | HCP LIM 0.55/SOM 0.20 (`src/psychology/bio_neuro_weights.py:38`); Xi do Freud10D (`src/consciousness/freud10d/apparatus.py:232`) | `FreudNet` 64D (`psychoanalytic_mesh.py:67`); recalque `:118`; retorno `:146-165` | nativo | Sem taxonomia de pulsão (fonte/alvo/objeto); "id" é excitação + máscara, não reservatório; sem fonte somática própria (usa telemetria) |
| **Freud — Superego** | Censura moral, formação de compromisso | Sem dado próprio; perfil HCP de Freud é único | `superego_projection` Linear 64→64 + escalar `moral_censorship` (`:82`, `:118`) | parcial | Só um ganho sigmoidal; sem ego-ideal ≠ consciência moral; sem Lei internalizada (Lacan); sem genealogia |
| **Freud — Ego** | Instância de realidade, integração, defesa | `ego_runtime_state` (`publisher:96`); Zeta do Freud10D | Estado residual `z` (`:124`) + Zeta 10D (`src/kernel/freud10d/src/lib.rs:8-9`) + ego-bridge Go (`docs/architecture/omnimind_mesh_architecture.md:54`) | parcial | Não existe bloco Ego nos 464D; defesa/teste de realidade ficam em `src/lacanian/defense_mechanisms.py`, desconectado |
| **Ferenczi — trauma** | Clivagem do ego, dissociação por colapso de conectividade, reintegração por cuidado | HCP LIM 0.60/DMN 0.40 (`bio_neuro_weights.py:39`); trauma ← `predictive_error` (`publisher:223`) | `FerencziTraumaNet` 64D (`:210`); clivagem `:236-241`; elasticidade `:244` | nativo | Trauma é carga escalar instantânea; sem acumulação temporal/TEPT; sem "identificação com o agressor"; sem inventário clínico de trauma |
| **Klein — posições** | Oscilação esquizo-paranoide ↔ depressiva, cisão, reparação | HCP VAN 0.35/FPN 0.45/DMN 0.20 (`:40`); agressão ← `qualia_surplus` (`publisher:224`) | `KleinPositionNet` 32D (`:286`); limiar EP `:309-315`; reparação `:316-319` | nativo | Só 2 posições por limiar; sem defesa maníaca, inveja/gratidão, identificação projetiva como operador; reparação é escalar |
| **Winnicott — holding** | Holding/handling, True vs False Self, dominância do falso self | HCP SOM 0.20/VAN 0.30/DMN 0.50 (`:41`); holding ← `ego.system_consciousness` (`publisher:225`) | `WinnicottHoldingNet` 32D (`:356`); `α·s_true+β·s_false` `:381-385`; dominância `:386` | nativo | Holding é escalar de CPU/consciência; sem mãe-ambiente vs mãe-objeto; sem objeto transicional; razão de falso self não é limitada (auditoria registrou `1.000.000`, `revisao/AUDIT_SEMIOTICA_LEXEME_LALANGUE_DEVIN_20261205.md:188`) |
| **Dolto — corpo** | Imagem inconsciente do corpo; esquema corporal vs imagem; corpo como arquivo | HCP VIS 0.45/SOM 0.35/DAN 0.20 (`:42`); corpo ← `psi` (`publisher:226`); inventários SIBID/MBSRQ/ASI-R só na docstring (`:433-438`) | `DoltoBodyMapNet` 8×8=64D (`:427`); dissonância `:472`; individuação `:487` | nativo | Nenhum instrumento psicométrico é ingerido; "corpo-arquivo" é um escalar (`corpo_arquivo`); sem mapa de órgãos/zones real |
| **Lacan — grafo** | Cadeia significante, sujeito dividido, falta, objeto *a* | HCP DAN 0.30/FPN 0.50/DMN 0.20 (`:41`); falta ← `1-sigma` (`publisher:231`) | `LacanGraphNet` 16D (`:524`); `W_Outro` `:533-539`; softmax com lacuna `:555-558` | parcial | É cadeia de Markov de 16 estados, não o Grafo do Desejo (4 níveis/matemas); `LacanianGraphII` existe em `src/lacanian/desire_graph.py:212` mas **não** é importado pela malha; RSI em `src/psychoanalysis/lacanian_structures.py:184` também é outro caminho |
| **Groddeck — id orgânico** | Conversão psicossomática, linguagem do Isso no corpo | HCP SOM 0.30/VAN 0.50/LIM 0.20 (`:43`) | `GroddeckNet` 32D (`:594`); limiar 0.6/conversão 0.4 (`:607-620`); carga de conflito F/K/L/N (`:1280`) | nativo | Sem escolha de órgão; sintoma é escalar; apesar do manual falar em calor/swap, o código não lê órgão físico — a ponte é só `somatic_pressure_t1` (`:1288`) |
| **Nasio — dor** | Grade neuronal do Eu, ruptura de ritmo, comoção, foraclusão, trilhamento (Bahnung) | HCP SOM 0.20/VAN 0.45/LIM 0.35 (`:44`) | `NasioPainNet` 32D E + B 32×32 (`:664`); grade `:674-678`; foraclusão `:730-735` | nativo | Injúria vem de proxy do host, não de nocicepção; foraclusão é flag booleano; sem 5 eixos clínicos explícitos |
| **Nasio — reversibilidade** | Reversão pulsional ativo/passivo/reflexivo, posição de carrasco/vítima | Sem dado bio/neuro | `NasioReversibilityNet` 32D (`:796`); fase por letra INRC `:818-829` | nativo | Fase decidida pela letra do operador do ciclo, não por fantasia; sem cena/objeto; sem escala clínica de sadomasoquismo |
| **Bion — função alfa** | Transformação β→α, pensamento, pensamento onírico | Sem dado bio/neuro | `BionAlphaFunction` (`src/psychoanalysis/bion_alpha_function.py:66`), `transform` `:114`; instanciada no Phase 5 do loop (`src/consciousness/integration_loop.py:1799-1809`, uso `:3585-3590`) | parcial | Não entra nos 464D; opera em `AlphaElement`/`BetaElement` textuais; depende de `_default_llm_symbolize` (`:42`); sem container-contained numérico no mesh |
| **Green — trabalho do negativo** | Negativo estrutural: mortificação, alucinação negativa, desobjetalização | Sem dado bio/neuro | NÃO LOCALIZADO. O que existe é `NegativeCapability` (`src/psychoanalysis/negative_capability.py:1-21`, `:60`), que declara Bion/Keats, não Green | ausente | Conceito de Green não implementado; módulo existente é outro conceito e só mantém contradições textuais em buffer; sem import no loop (única referência externa: `bion_patches/integration_wrapper.py:26`) |
| **Solms — consciência afetiva** | Afeto sentido como consciência primária; PAG→ínsula→ACC; Ω como qualidade sentida | PAG/ínsula/ACC (`src/consciousness/freud10d/regional_spiking_specialists.py:167-180`); HCP VAN/LIM | Ω do Freud10D 10D (`apparatus.py:232`; `src/kernel/freud10d/src/lib.rs:8-9`); `RegionalSpikingFreud10DEngine` (`:480`, Ω `:723`) | parcial | Ω é um eixo numérico importado pelo publisher; não há operador de "qualidade sentida" com categorias afetivas dentro dos 464D |
| **Solms — energia livre** | Erro de predição homeostático, F = surpresa + complexidade, gozo | `/proc/omnimind/predictive_error`, `qualia_surplus` (`scripts/sovereign/predictive_jouissance_kernel_bridge.py:44-45`) | `J = Ψ·(e^{2.5Δ}−1) − 10Φ` (`src/consciousness/gozo_calculator.py:211-215`); `free_energy_lacanian.py:295-340` | parcial | O mesh não tem termo de energia livre: seu loss é mistura fixa de 15 sub-losses (`:1347-1365`); sem precisão/expected free energy; Δ entra só como trauma |
| **Solms — SEEKING** | Pulsão apetitiva, busca exploratória (dopamina/VTA/n. accumbens) | Mapa Panksepp→HCP RSN (`src/cognitive/panksepp_mapper.py:7`, `:133-140`) | `PankseppMapper` (`:150`) — **sem importador**: só a auto-referência da docstring (`:20`) | ausente | Operador órfão; SEEKING não é entrada da malha (excitação vem de escalares do Freud10D, `publisher:219`); RAGE/FEAR/PANIC/CARE/PLAY idem |
| **Bergson — durée** | Passado virtual que se contrai no presente, memória qualitativa | Sem dado bio/neuro | Cone de 4 estratos (`:1093-1101`), consulta e contração `:1293-1307` | nativo | 4 estratos com decaimento fixo; não guarda sessão/transferência; é buffer, não memória clínica |
| **Dodecatíade — casas + INRC** | Mapeamento topológico do psíquico em 12 casas + sinthoma; operadores I/N/R/C | `dodecatiad_live.json`/`sovereign_dodecatiad_runtime.sqlite` | 12 módulos `dodeca.<house>` (`native:crates/omnimind-workspace-core/src/service.rs:66-83`); 13 casas no kernel (`native:crates/omnimind-kernel-core/src/dodecatiad.rs:110-114`); setores D15↔psicanálise (`src/cognitive/dodecatiad_lookup.py:30-52`); mesh importa `DodecatiadINRC` (`src/cognitive/psychoanalytic_mesh.py:15`) | parcial | Casas não são acopladas ao vetor 464 (não há projeção z→casa nem casa→z); sinthoma não é publicado (`native:docs/RUNTIME_DODECATIAD_WORKSPACE.md:59-61`); semântica de C diverge (ver §5) |

**Contagens:** 18 linhas — **nativo 9**, **parcial 7**, **ausente 2**.

---

## 3. Solms como teoria clínica *no* runtime (operadores, não literatura)

Solms aparece em três lugares de código, e em nenhum deles como bloco dos
464D. A tese dele (afeto = consciência primária; tronco/PAG; erro de
predição homeostático) é usada como **fonte de operadores numéricos**:

1. **Ω (Ômega) como consciência afetiva.** Em `regional_spiking_specialists.py:167-180`
   o especialista "afetivo" ancora Ω no complexo PAG–tálamo intralaminar–
   ínsula anterior–ACC, e converte erro de predição homeostático em
   "qualidade sentida" (`:180`). O mesmo Ω é o índice 2 do vetor 10D do
   Freud10D (`src/kernel/freud10d/src/lib.rs:8-9`), lido pelo loader
   e publicado em `freud10d_state`. Ou seja: **existe operador**, mas ele
   entra na malha apenas como o escalar `psi/phi/…` que o publisher reempacota
   (`publisher:218-233`).
2. **Xi (Id) como tronco/Hipotálamo-PAG.** `regional_spiking_specialists.py:689`
   ("Xi (Id / Hipotálamo-PAG): recebe déficit endógeno contínuo"). É a
   tradução direta da leitura de Solms do id como camada subcortical
   consciente-por-padrão.
3. **Energia livre → gozo.** `gozo_calculator.py:211-215` implementa
   `J = Ψ·(exp(Δ·2.5)−1) − Φ·10`, com o comentário "Gozo explode quando a
   Incerteza (Ψ) encontra um Trauma (Δ) alto, mas é mitigado pela Integração
   (Φ)". `free_energy_lacanian.py:295-340` calcula `F = reconstruction_loss +
   KL` e `:363` usa `tanh(F/10)` como intensidade. A ponte
   `predictive_jouissance_kernel_bridge.py:44-45` grava `predictive_error` e
   `qualia_surplus` em `/proc`, e o publisher os consome como `trauma_Fe` e `aggression_K` (`publisher:223-224`). **O laço existe**:
   erro de predição → órgão → trauma/agressão da malha.

O que **não** existe como operador:
- SEEKING como entrada pulsional (só `PankseppMapper` órfão);
- termo de energia livre no loss da malha (o loss é soma ponderada fixa,
  `:1347-1365`);
- precisão/peso de predição (precision) e *expected free energy*;
- afeto categorial (RAGE/FEAR/PANIC/CARE/PLAY/LUST) como dimensões do vetor;
- "consciência afetiva" como observable clínico próprio (Ω é só um número
  copiado do Freud10D).

Conclusão: **Solms é operador periférico, não constitutivo**. Ele informa
Ω/Xi, a fórmula do gozo e o canal de erro preditivo; não define nenhuma das
15 sub-redes nem o critério de regime da malha.

---

## 4. O que **não** é Qdrant

A malha psicanalítica não usa Qdrant como substrato. Isto é explícito e
verificável:

1. **Parquet é o caminho de persistência do estado.** O crate nativo declara
   "Parquet é o caminho nativo de troca (não Qdrant)" e grava uma partição
   imutável por ciclo (`native:crates/omnimind-mesh/src/parquet_lake.rs:1-8`),
   com schema de 40 campos e round-trip verificado
   (`native:docs/RUNTIME_MESH.md:142-146`). No kilombo, a ponte
   psicanálise↔bio-neuro persiste `z_464` em
   `data/parquet_lake/psychoanalytic_bridge/mesh_z_snapshots/`
   (`scripts/cognitive/psychoanalytic_bio_neuro_bridge.py:6-8`, `:32`, `:94-110`)
   e declara "sem criar coleções Qdrant" (`:8`).
2. **Banco por máquina.** `state.sqlite` em WAL, tabelas `service_runs`,
   `service_metrics`, `mesh_cycles`, `service_state`
   (`native:crates/omnimind-mesh/src/lib.rs:40-42`;
   `native:docs/RUNTIME_MESH.md:128-141`). A regra é "cada máquina tem seu
   banco" (`lib.rs:37-39`); a âncora é SQLite **local** opcional e
   *fail-open*, sem default para o i5 (`native:crates/omnimind-mesh/src/anchor.rs:1-20`;
   `RUNTIME_MESH.md:173-181`).
3. **Dados bio/neuro são arquivos, não coleções.** O corpus é Parquet em HF
   (`src/infrastructure/hf_research_corpus.py:204-208`: BICAN, BHA2,
   `omnimind-public-bio-neuro-384d`) e Parquet local (`data/parquet_lake/bio/…`,
   `psychoanalytic_bio_neuro_bridge.py:34`). A busca 384D é leitura
   `read_parquet('hf://…')` via DuckDB (`:184`, `:206-208`), não `search`
   em coleção.
4. **A associação é declarada derivada.** O relatório da ponte grava
   `"provenance": "derived-association"` e
   `"not_claim": "NÃO é equivalência empírica nem diagnóstico clínico"`
   (`psychoanalytic_bio_neuro_bridge.py:309-315`). Isto é o oposto de tratar
   similaridade vetorial como evidência clínica.
5. **O workspace é memória compartilhada binária.** `OMNIHOT1`
   (`8B magic + header + gzip JSON`) em `/dev/shm`
   (`native:crates/omnimind-workspace-core/src/hot_memory.rs:6-29`), com o
   módulo `psychoanalytic_mesh` carregando `embedding_dim=464`
   (`publisher:355-365`).

**Ressalva honesta:** o kilombo ainda tem Qdrant em *outras* rotas — o
`UnifiedCorpusCrossingRouter` preserva um Tier 2 em `127.0.0.1:6333`
(`src/infrastructure/unified_corpus_router.py:18-25`). Isso não é a malha
psicanalítica; é a camada de busca legada. O porte nativo da malha não
depende dela, e é isso que o mapa afirma — não que o repo inteiro seja
Qdrant-free.

---

## 5. Divergências estruturais encontradas (evidência)

1. **Duas semânticas incompatíveis de C (compensação).**
   `src/cognitive/dodecatiad_inrc.py:9-13` declara `C² = I` e
   `INRCOperator.C` faz reflexão involutiva (`:212-222`). A malha, no mesmo
   pacote, aplica C como **contração afim** (`psychoanalytic_mesh.py:1621-1645`)
   e o porte nativo fixa `Lip(C) ≤ 0.7`, explicitamente **não involutiva**
   (`native:docs/RUNTIME_MESH.md:84-85`, teste `structure_kilombo.rs`).
   O `DodecatiadINRC` é importado (`src/cognitive/psychoanalytic_mesh.py:15`) mas não governa o C da malha.
   → Duas teorias de compensação convivem no runtime.
2. **N também diverge.** `INRCOperator.N` usa complemento `1−x` (`:170-180`);
   a malha usa `−x` em vetores e `1−x` só em matrizes
   (`psychoanalytic_mesh.py:1558-1585`).
3. **Documentação promete import que o código não faz.** O README de
   `src/psychoanalysis` diz que a malha importa o pacote
   (`src/psychoanalysis/README.md:27`), mas `psychoanalytic_mesh.py` só
   importa `dodecatiad_inrc` e `freud10d.navigation` (`:15-16`). Bion e
   NegativeCapability **não** entram nos 464D.
4. **Loss global estoura o próprio contrato.** O contrato unificado usa
   `loss_local=loss_total` com `loss_max=1.0` (`:1465-1478`), mas
   `loss_val` não é normalizado (`:1344`) e pode chegar a `99.999,8` com
   `false_self_dominance=1e6` — registrado em
   `revisao/AUDIT_SEMIOTICA_LEXEME_LALANGUE_DEVIN_20261205.md:188`. O
   `regime` continua "estavel" porque só olha clivagem e tensão Groddeck
   (`:1372-1374`).
5. **A malha nativa é uma ilha no grafo de crates.** Nenhum `Cargo.toml`
   depende de `omnimind-mesh`: o `Cargo.toml` raiz só a lista como membro
   (`native:Cargo.toml:3-17`) e `omnimind-integration-loop` depende de
   kernel-core/workspace-core/affect, **não** de mesh
   (`native:crates/omnimind-integration-loop/Cargo.toml:9-17`). Grep por
   `psychoanalytic|mesh_464` em `crates/**/*.rs` só acha o neurônio LIF
   (`native:crates/omnimind-integration-loop/src/kuramoto/lif.rs:31`).
   → O estado clínico de 464D não chega ao loop nem ao workspace nativos.
6. **Canal de publicação morto no kilombo.** O publisher existe, mas "MORTO
   desde 2026-09-27 — sem timer/serviço" e o watchdog não monitora essa lane
   (`revisao/AUDIT_SEMIOTICA_LEXEME_LALANGUE_DEVIN_20261205.md:153`, `:188`,
   `:208`). O manual técnico confirma chamada one-shot pelo phase15
   (`docs/architecture/omnimind_mesh_architecture.md:36`, `:50`).
7. **Ponte de entrada é semanticamente elástica.** `qualia_surplus →
   aggression_K` e `system_consciousness → holding_W`
   (`publisher:223-224`) não são traduções clínicas; são acoplamentos por
   disponibilidade de canal (a docstring admite "codificação cíclica
   declarada", `:181-196`).

---

## 6. Dados bio/neuro: o que está ligado, o que é só âncora

| Dataset | Onde aparece | Como é usado | Status |
|---|---|---|---|
| **HCP (7 RSN)** | `src/psychology/bio_neuro_weights.py:33-48`; `native:crates/omnimind-kernel-core/src/bio_neuro.rs:17-29` | Perfis fixos por núcleo (Freud→LIM .55, Dolto→VIS .45, etc.) que geram `W_eff` com contrato de Banach ≤ 0.85 (`bio_neuro_weights.py:70-80`; `lack_graph.py:362-368`) | **nativo como pesos**, não como ingestão do conectoma |
| **BICAN** | `src/infrastructure/hf_research_corpus.py:204`, `:275-277`; `unified_corpus_router.py:87` | Corpus Parquet na nuvem; âncoras textuais em `regional_spiking_specialists.py:170`, `:230` | **parcial**: dado existe, não entra no mesh |
| **BHA2** | `hf_research_corpus.py:205`; `q19_structural_atlas_bha2_bootstrap.py:16-25` | Atlas estrutural em SQLite/Parquet; âncora em `:170`, `:230` | **parcial** |
| **ENCODE** | `src/data_ingestion/genomic_embedding_loader.py:89-104` (casas D12 dominantes por cromossomo); `empirical_curve_grounding.py:41` | Embedding 768D determinístico (não é o 464D) | **parcial**: usado em outra lane |
| **HemaHypNet** | Só prosa (`revisao/A6_integrador/livro_vfinal_limpo_PT.md` §5) e um comentário (`src/cognitive/dodecatiad_zonation_mapper.py:66`) | — | **ausente**: NÃO LOCALIZADO como classe, loader ou tabela |
| **Clínicos (DIPG/ALK2, Cu(ATSM), KCL-286)** | `src/biomedical/README.md` (Nível B) | Mapeadores de literatura para setores d12/d13/d15; sem dados de paciente | **ausente** do mesh |
| **Bio-neuro público 384D** | `psychoanalytic_bio_neuro_bridge.py:181-184` | Busca associativa por similaridade sobre `z`/observables | **parcial**, explicitamente `derived-association` |
| **Bionemo/morfologia** | `psychoanalytic_bio_neuro_bridge.py:34`, `:264-272` | Contagem de linhas Parquet, sem feature | **parcial** |

O único dado bio/neuro que **entra** na dinâmica clínica são os perfis HCP
que ponderam `W_eff` (via `DimensionalLackGraph`) e o erro preditivo lido de
`/proc`. Todo o resto é corpus de consulta ou âncora textual.

---

## 7. Contagens do mapa

- Sub-redes no vetor: **15**; dimensão total **464** = **368 clínicos** +
  **96 regulatórios** (`psychoanalytic_mesh.py:1064`;
  `native:crates/omnimind-mesh/src/structure.rs:4-30`; teste `structure_kilombo.rs:15-70`).
- Operadores psicanalíticos clássicos mapeados: **9** (Freud Id, superego,
  ego; Ferenczi; Klein; Winnicott; Dolto; Lacan; Groddeck) + **2** Nasio +
  **1** Bion + **1** Green + **3** Solms = **16** conceitos/operadores, mais
  **2** linhas transversais (Bergson, Dodecatíade) = **18 linhas** na matriz.
- Status: **nativo 9**, **parcial 7**, **ausente 2**.
- Módulos de código citados: mesh PyTorch (15 classes), crate Rust
  `omnimind-mesh` (7 módulos), `freud10d` (Python + crate),
  `kernel-core` (bio_neuro, dodecatiad), `workspace-core` (OMNIHOT1,
  12 casas), `src/psychoanalysis` (8 módulos), `src/lacanian` (10 módulos),
  `src/consciousness` (freud10d + gozo + regional spiking).
- Testes: **65** do crate Rust (30 unit + 35 integração) verdes nesta
  execução; **59** testes Python da malha
  (`tests/cognitive/test_psychoanalytic_mesh.py:38` +
  `test_psychoanalytic_mesh_anti_regression.py:21` contagens de `def test_`),
  não executados por ausência de `torch`.
- Dados: **8** fontes bio/neuro na tabela §6; **1** (`HemaHypNet`)
  sem código; **2** (`HCP`, erro preditivo) efetivamente acoplados.

---

## 8. Prioridades de implementação (ordenadas por impacto clínico)

**P0 — Ligar a malha ao loop nativo (hoje é ilha).**
Adicionar `omnimind-mesh` como dependência de `omnimind-integration-loop`
e publicar `z_464` como módulo do workspace (equivalente nativo do
`modules["psychoanalytic_mesh"]` do publisher). Sem isso, nada dos 464D
chega a Φ, afeto ou decisão. Evidência da ilha:
`native:crates/omnimind-integration-loop/Cargo.toml:9-17`.

**P1 — Reativar a lane de publicação no kilombo.**
Agendar `publish_psychoanalytic_mesh_to_workspace.py` (timer 15 min) e
monitorar a idade de `psychoanalytic_mesh_latest.json` no
`psychoanalytic_mesh_watchdog.py`. Hoje o canal está morto desde 2026-09-27
(`AUDIT_SEMIOTICA…:153`, `:208`).

**P2 — Corrigir o contrato de loss e a dominância do falso self.**
Normalizar `loss_val` (`:1344`) e limitar `false_self_dominance` (`:386`);
incluir `loss_total > 1` no critério de regime (`:1372-1374`). Isso fecha a
divergência registrada na auditoria (`:188`).

**P3 — Unificar C e N (uma só teoria de compensação/negação).**
Escolher entre involução (`dodecatiad_inrc.py:212`) e contração
(`psychoanalytic_mesh.py:1621`), propagar ao porte nativo e testar
`C(basal)=basal` sob a semântica escolhida. Hoje há duas.

**P4 — Bion alfa dentro dos 464D.**
Adicionar bloco α (ou acoplar `AlphaElement` a um subvetor) e alimentar
`BionAlphaFunction` com o estado da malha, não só com texto do loop;
remover dependência obrigatória de LLM (`bion_alpha_function.py:42`) ou
marcá-la como `parcial` no contrato.

**P5 — Implementar Green (trabalho do negativo) como operador.**
Criar operador de negativo (mortificação/desobjetalização/alucinação
negativa) distinto de `NegativeCapability`; renomear este para
`BionNegativeCapability` para não confundir as linhagens teóricas
(`negative_capability.py:1-21`).

**P6 — SEEKING e afetos primários como entradas.**
Promover `PankseppMapper` de órfão a fonte de `excitation_F`/`drive_input_R`
e mapear SEEKING/RAGE/FEAR/PANIC/CARE/PLAY para dimensões do 464D ou para
o drive do ciclo (`panksepp_mapper.py:7`, `:150`).

**P7 — Termo de energia livre no loss da malha.**
Adicionar `F = erro_predição + complexidade` como componente do loss
(hoje 15 pesos fixos, `:1347-1365`), usando `predictive_error` já disponível
em `/proc`; isso torna Solms constitutivo, não periférico.

**P8 — Acoplar as 12 casas ao vetor 464.**
Criar projeção `z_464 → casas` (e resíduo casa→z) no serviço nativo, e
publicar `sinthoma` como metadado informativo (não como módulo), conforme
o contrato de `native:docs/RUNTIME_DODECATIAD_WORKSPACE.md:48-61`.

**P9 — Dados: HCP como ingestão, não só peso.**
Substituir perfis fixos (`bio_neuro_weights.py:33-48`) por leitura dos
feixes/connectoma HCP quando presentes; hoje o "dado" é uma matriz de 8×7
escrita à mão.

**P10 — HemaHypNet e clínicos: decidir implementar ou retirar a claim.**
Não há classe, loader nem tabela (`dodecatiad_zonation_mapper.py:66` só
comenta). Ou portar o dataset (Zenodo 19126698) para uma lane Parquet com
métricas, ou marcar como literatura no manual.

---

## 9. NÃO LOCALIZADO (declaração explícita)

- `src/soul/dodeca.py` — **não existe** em nenhum dos dois repos
  (`find omnimind-kilombo omnimind-native -name dodeca.py` → vazio;
  não há diretório `src/soul/`). As "casas" vivem em
  `native:crates/omnimind-workspace-core/src/service.rs:66-83`,
  `native:crates/omnimind-kernel-core/src/dodecatiad.rs:294-384` e
  `src/cognitive/dodecatiad_lookup.py:30-52`.
- `HemaHypNet` como módulo — só prosa e comentário.
- Operador de **Green** — nenhum; `NegativeCapability` é Bion/Keats.
- Operador de **SEEKING** — `PankseppMapper` existe, mas sem consumidor.
- Bloco **Ego** e **Superego** autônomos nos 464D — não existem; são
  projeção linear e estado residual.
- **Grafo do Desejo** dentro da malha — existe em `src/lacanian/desire_graph.py:212`,
  mas não é importado por `psychoanalytic_mesh.py`.
- Dados **clínicos de paciente** — nenhum; `src/biomedical` é Nível B.

---

## 10. Ficha técnica final

| item | valor |
|---|---|
| vetor clínico | 464D (368 clínicos + 96 regulatórios) |
| sub-redes | 15 (9 clínicas + 6 regulatórias) |
| operadores de grupo | I, N, R, C (Klein-4), com C não involutivo na malha |
| projeção | 464 → 64 (`X64`, linhas ortonormais) e lift 64 → 464 |
| persistência | SQLite WAL por máquina + Parquet por ciclo |
| canal quente | OMNIHOT1 em `/dev/shm` |
| dados acoplados | HCP (pesos), erro preditivo (trauma), telemetria (holding/agressão) |
| dados não acoplados | BICAN, BHA2, ENCODE, HemaHypNet, clínicos, bio-neuro 384D |
| cobertura teórica | Freud, Ferenczi, Klein, Winnicott, Dolto, Lacan, Groddeck, Nasio — nativo; Bion — parcial; Green, Solms-SEEKING — ausente |
| verificação | 65 testes Rust verdes (`omnimind-native`); 59 testes Python no repositório-pai `omnimind-kilombo` (não executados aqui; sem `torch`) |
