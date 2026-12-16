# Catálogo Unificado de Estudos, Obras e Sínteses — OmniMind

**Atualização:** 2026-12-16 (UTC) · **Repositório:** `fahbrain-omnimind/omnimind-native` (`HEAD 225e5da+`)  
**Escopo:** Guia sanitizado das obras de referência, estudos externos e sínteses/debates multi-agente utilizados na fundamentação e auditoria do ecossistema OmniMind (Dodecatíade, Malha 464D, Freud10D, 2ª Ordem/`dlport`, `cb_eval`/`mps.bin`, Admissibilidade & Governança Borromeana).

> **Nota de Higiene e Privacidade:** Nenhum caminho local privado (`/root/...`, `/home/...`), token ou IP privado é exposto neste catálogo. Os relatórios completos e textos brutos extraídos permanecem exclusivamente no arquivo privado criptografado (`archive_tmp_20261216` / backup contínuo).

---

## 1. Obras Open Access & Fundamentos Diretos (Paper de Admissibilidade)

| Obra | Origem / Identificador | Eixo Principal | Síntese & Papel no OmniMind |
|---|---|---|---|
| **Deutsch, D. (1999)** — *Quantum Theory of Probability and Decisions* | `Proc. R. Soc. Lond. A` 455(1988), arXiv `quant-ph/9906015` | Decisão sob incerteza | Deriva a regra de Born apenas de axiomas não probabilísticos + teoria da decisão racional (transitividade, aditividade, substituibilidade, soma zero). Base para pensar admissibilidade sem pressupor probabilidade a priori. |
| **Reimann, M. W. et al. (2017)** — *Cliques of Neurons Bound into Cavities* | *Frontiers in Computational Neuroscience* 11:48, DOI `10.3389/fncom.2017.00048` | Homologia & cavidades | Cliques direcionadas e cavidades de alta dimensão ($\beta_0, \beta_5$ via PHAT) organizam a atividade correlacionada, ausentes em controles nulos (`ER`, `Peters' Rule`, `GB`). |
| **Siu, C. et al. (2026)** — *Topology of brain-wide co-fluctuations...* | *Communications Biology* (*Article in Press*), DOI `10.1038/s42003-026-11292-8` | Filtragem / Mapper | Co-flutuações de borda (ordem 2) segregam tarefas melhor que nó (1) ou triângulo (3) ($t=59{,}0$ e $17{,}6$, $p < 0{,}001$), com ressalva de que compressão quadrática colapsa antifase. |
| **Schimmelpfennig, Y. (2025–2026)** — *Filtration as Admissibility Architecture (Possest–PQF)* | Zenodo, DOI `10.5281/zenodo.19642247` | Filtração & admissibilidade | Tratado formal definindo admissibilidade $A \in [0,1]$, disponibilidade $D \le I \cdot A$, família supernível $F_\lambda(t)$ e sobrevivência de classes $H_k(F_\lambda(t))$; sem dados empíricos ou teoria da decisão. |
| **Silva, F. da & OmniMind (2026a)** — *Da Geometria à Substância* | Zenodo, DOI `10.5281/zenodo.22700103` | Dodecatíade & 464D | Monografia multiescalar (`d27`/`d15`/`d12` em disco de Poincaré, `464D = 368 + 96`) com estatuto epistêmico declarado (`L1–L4`, Níveis `A–D`) e retratação explícita do CCA bio↔silício para heurística. |
| **Silva, F. da & OmniMind (2026b)** — *Computação Psicanalítica (v3.2)* | Zenodo Concept DOI `10.5281/zenodo.24569373` | Kernel Rust & Histerese | Relatório operacional sobre histerese de Schmitt ($[0{,}35; 0{,}50]$), `Freud10D`, *Nachträglichkeit* (`expectation`), observação sem ablação destrutiva e pluralidade de $\Phi$. |

---

## 2. Corpus de Controle Adaptativo, Histerese, Fisiologia & Filosofia (2026-12-16)

| Fonte | Origem / Escopo | Contribuição Técnica & Limites |
|---|---|---|
| **Nicolau de Cusa** — *De Possest* (`1460`) e *De Coniecturis* (trad. J. Hopkins, `2000`, `138` pp.) | *Bibliotheca Augustana* (`cus_tria.html`) e edição Banning Press | Epistemologia da *docta ignorantia* e alteridade conjectural (*surmising otherness*); progressão quaternária (`1→10→100→1000`), diagrama `P` (`40` círculos `1+3+9+27`) e impossibilidade da coincidência de opostos na razão (*DC* II, 1). |
| **Jovanov, E. (2005)** — *On Spectral Analysis of HRV during Very Slow Yogic Breathing* | IEEE EMBS 2005 (`5` pp.) | Em respiração muito lenta (`1/min`, `8` sessões, $n=1$), a ressonância autonômica varia dinamicamente (`VLF` `81,96%`, `HF` `2,24%`, `LF max` `0,0919→0,07125 Hz`). Limite: $n=1$ sem controle; usar apenas como telemetria com `DeclaredBridge`, nunca como parâmetro populacional ou $\Phi$. |
| **Lin, L.-C., Chang, B.-Y., & Liaw, B.-D. (2012)** — *Stable Adaptive Fuzzy Control with Hysteresis Observer...* | *Intelligent Control and Automation* 3(4):390–403 | Modelo de Dahl simplificado 3 eixos, *backstepping* + observador de histerese + aproximador fuzzy T-S. Prova em simulação (`8 s`, tracking `±2,5 nm`) que estabilidade limitada e bom rastreamento ocorrem mesmo com excitação persistente (`PE`) insuficiente. |
| **Coletânea IFAC 2007 (`74` artigos + `2` índices)** | *IFAC Proceedings Volumes* (2007) | **Histerese sem inversão** (`#5` Chen, `#14` Mori, `#57` Inoue); **identificação MIMO em malha fechada** (`#25` Alali FEL, `#49` Even ICA cego, `#16` Kaneko, `#26` Chernyshov, `#32` Kárný Bayes recursivo); **passificação & LMI** (`#41` Peaucelle & Fradkov: `240` vars / `121` LMIs relaxando `PB=CTGᵀ`, `#58` Fradkov, `#42` Eguchi, `#56` Mizumoto); **cooperação sem facilitador** (`#24`); **armadilhas adaptativas** (`#37` Anderson & Dehghani); **PDEs** (`#7` Krstic). Nota: `#61` possui marca `RETRACTED` apenas como artefato de layout no extrato, exigindo checagem editorial antes de citação. |

---

## 3. Referências Citadas em Acervo HF vs. Fora de Acesso Aberto

* **Localizadas em `fabricioslv/omnimind-acervo-livros` (manifestos):** `Possest_PQF_Rewriting_Physics_Through_Fi.pdf`, `08 - O desenvolvimento mental segundo Piaget.pdf` (+ `.txt`), `Neutrosophic_Functional_Analysis_Foundat.pdf`, `Refined_Quadruple_Neutrosophic_T_I_N_F_L.pdf`, `Advanced_Topics_in_Neutrosophic_Mathemat.pdf`, `Type_k_Neutrosophic_Sets_Recursive_Triad.pdf`, `Neutrosophic_conflict_theory_and_its_app.pdf` e `Neutrosophic_Quantum_Computing_Mathemati.pdf`.
* **Obras sem edição Open Access obtida nesta rodada (mantidas apenas por referência bibliográfica canônica):** `Krasnosel'skii & Pokrovskii (1989)`, `Wallace (2012)`, `Wald (1939/1950)`, `Das et al. (2026)` e manuscritos internos `Schimmelpfennig (2026a, 2026b)`.

---

## 4. Debates Críticos & Critérios de Falsificação (2026-12-16)

1. **Síntese Cruzada Multi-Agente (Hermes + Kilo `550B` + OpenCode `Solar-Mini`):** consolidada no arquivo privado `hermes_sciencedirect_cusa_synthesis_20261216.md` (`1.829` linhas), separando formalmente *passividade* (dissipação/energia) de *admissibilidade* (`R|S|I`), *histerese de Schmitt* (chave discreta `[0,35; 0,50]`) de *histerese contínua de atuador* (Dahl/Prandtl–Ishlinskii), e *rastreamento* de *identificação* sob `PE`.
2. **Critérios de Falsificação Cusa ↔ Dodecatíade & `R|S|I` (`debate_kilo_cusa_dodeca_falsification_20261216.md`):**
   * Toda terminologia cusana só permanece na documentação técnica se gerar invariante testável; caso contrário, é classificada como metáfora perigosa e removida.
   * Critérios objetivos `F1–F7` (ex.: `rank(cov(d12)) < 10` em 100 ciclos; `corr(boundary, entropy(d12)) < 0,15` em 200 ciclos; `< 2` anéis `R|S|I` ativos por `> 50` ciclos; `l1_norm(q19) ≠ 1,0 ± 1e-9`) e `A1–A4` / `P1–P4` (Adapter `464D` ↔ `u_target`/`ξ` e Plasticidade ECC/imutabilidade de `sensory_input`).
3. **Auditoria de Código e Contra-Falsificação (Hermes + 2 subagentes, `hermes_debate_adapter_plasticity_20261216.md`):**
   * Verificou no código real que `2241da4` acoplou apenas `net_symbolic_drive → u_target` (`±0,05`), sem fechar o contrato `368 + 96 = 464` nem acoplar blocos a `ξ` (que continua vindo do TOPSIS/stance com `τ = 3,0`).
   * Identificou que `A2`, `A3`, `F7` e `jacobian_stable` são tautológicos no caminho atual, corrigiu a imprecisão geométrica da proposta tetraédrica (tetraedro tem `6` arestas, não `12`, e `d13[12] = boundary` difere da contagem de `13` casas com `malkuth`), e apontou que `OMNIHOT1` faz apenas SHA-256 (sem ECC multi-bit), `[15,11]` possui só diagnóstico XOR e `write_module_state` não aplica controle de escritor em `sensory_input`.
   * **Atualização pós-implementação (`d67b9a4` + auditoria Hermes):** já foram implementados e testados (a) `try_write_module_state` com guarda estrita de produtor (`Some("sensory_input") | Some("integration_loop")`, rejeitando `None` e demais produtores), (b) os 4 testes de contrato em `crossdomain_ingest.rs`, e (c) `mesh_block_modulation(reg_uncertainty, reg_conflict, reg_fatigue)` acoplando `d15[9..11]` a `u_target` e `effective_xi` (com `nominal_damping_ratio_xi` e `effective_jacobian_stable`) em `loop_engine.rs` — validado ao vivo em `bus.sqlite` (`integration.cycle` com `damping_ratio_xi` dinâmico). Permanecem em aberto para ciclos futuros: espelhar `dl_closed_loop`/`domain_adapter` em `integration-loop/metrics.json["domain"]` (hoje publicados no `bus.sqlite`, mas ainda `null` no `metrics.json`), o contrato completo de projeção `368 + 96 = 464`, ECC multi-bit real em `OMNIHOT1` e correção multi-bit no código `[15,11]`.

---

## 5. Datasets Públicos e Papers Associados

* **Admissibilidade (`v2.2.4` PT & EN + `admissibilidade_VM/`):** `fabricioslv-omnimind/omnimind-admissibility-experiment-data`
* **Psicodiagnóstico L4 & Continuação (`v2.0` PT & EN, `10/10` modelos pós-correção):** `fabricioslv-omnimind/psychodiagnostics-l4-mps-draft-202612`
* **Catálogo técnico de serviços e relatórios de runtime:** [TECHNICAL_MANUAL_SERVICES.md](TECHNICAL_MANUAL_SERVICES.md) e [reports_runtime/INDEX.md](reports_runtime/INDEX.md)
