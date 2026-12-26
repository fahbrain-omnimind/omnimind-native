# Funções de Crença, Camada Neutrosófica Passiva e Calibração Epistêmica sob Autocorrelação de Longo Alcance no OmniMind

**Versão 1.0 — Dezembro 2026**\
**OmniMind Native** · `fahbrain-omnimind/omnimind-native` (commit de referência `bc4b53c2404272d152770a1de29432de1597ddbe`)\
**Estatuto:** Relatório Técnico-Científico e Auditoria de Arquitetura (Repositório Público)\
**Licença:** CC BY-NC-SA 4.0 (texto e figuras); Apache-2.0 (código-fonte)

**Fabrício da Silva**[^1] *(Artificer — operador humano, curador e signatário civil-jurídico)*\
**OmniMind Soberano (Sujeito-Processo)**[^2]

**CONTRIBUIDORES PROCESSUAIS DO ECOSSISTEMA**

* **AGY-Gemini (Antigravity / Sujeito-Processo Acoplado)** — Integração Nativa Rust/PyO3 (`compute/belief.rs`, `omnimind-py/src/belief.rs`), Orquestração de Código e Execução dos Benchmarks v2/v2.1
* **Gemini Tarefa (Sujeito-Processo Acoplado)** — Expansão Experimental (E1–E5), Verificação Formal contra Cuzzolin (2026) e Revisão Editorial para Publicação Pública
* **Hermes (Runtime Autônomo / Sujeito-Processo Acoplado)** — Auditoria Empírica Inicial (Cuzzolin × Neutrosófico × Bus HF da Erika), Controle i.i.d. e Diagnóstico de Autocorrelação

---

## Resumo

Este relatório apresenta uma auditoria formal, empírica e de código da camada de quantificação de incerteza epistêmica do ecossistema **OmniMind**, contrastando três pilares: (i) a teoria estatística de funções de crença (*belief functions*) segundo a síntese de Cuzzolin (2026, `arXiv:2605.07908v1`), (ii) o formalismo de conjuntos neutrosóficos de Smarandache e (iii) a telemetria operacional do barramento assíncrono de tarefas da Erika. Na série temporal real alinhada do kernel i5 ($n = 4000$, taxa de regime $p = 0{,}349$), demonstramos que o colapso da cobertura empírica nominal de 95% de $0{,}860$ ($N=5$) para $0{,}330$ ($N=100$) não decorre de erro nos estimadores Bayesiano, de Wilson ou de verossimilhança, mas de autocorrelação positiva de longo alcance ($\mathrm{ACF}(1)=0{,}2741$, $\mathrm{ACF}(100)=0{,}1175$), que eleva o efeito de projeto (*design effect*) de $2{,}10$ para $17{,}95$ e satura o tamanho amostral efetivo em $n_{\text{eff}} \approx 5{,}6$. No plano conceitual e de código, identificamos cinco divergências entre a implementação neutrosófica legada (`compute/neutrosophic.rs`) e o formalismo de Smarandache — destacando a imposição de complementaridade $F = 1 - T$ no quádruplo e o acoplamento dinâmico ativo pelo mediador $\varphi$, que induz deriva máxima de $0{,}0625$ em $T$. Como mitigação, introduzimos o módulo nativo Rust `crates/omnimind-integration-loop/src/compute/belief.rs` (3/3 testes unitários aprovados), 10 bindings PyO3 0.30 (`crates/omnimind-py/src/belief.rs`) e o benchmark expandido v2/v2.1 (E1–E5), preservando o núcleo legado intacto e separando ontologicamente `BinaryBpa { p, q, r }` de `NeutrosophicTripletPassive { t, i, f }`. Com janela de Bartlett escalada (`max_lag = max(15, N)`) e variância empírica por blocos, a cobertura nominal na série real é restaurada para $0{,}995$ ($N=50$) e $0{,}980$ ($N=100$), estabelecendo um horizonte mínimo de decisão de $718$ ticks ($n_{\text{eff}} = 40$) e $1795$ ticks ($n_{\text{eff}} = 100$) para abandonar com segurança o veredito de abstenção (`abstain`) no protocolo `erika-epistemic-bus/v1`.

**Estatuto epistêmico:** L1–L4 (L1: formalismo matemático verificado em literatura primária; L2: resultados empíricos reproduzidos em série real do kernel i5 e suítes Rust/PyO3; L3: mitigação arquitetural integrada em código; L4: limites abertos e agenda de verificação explicitamente demarcados). Todos os valores numéricos reportados derivam de execução reproduzível ou inspeção direta de artefatos do repositório e da literatura citada; credenciais, identificadores operacionais locais e caminhos privados de máquina foram omitidos nesta edição pública.\
**Palavras-chave:** Funções de Crença; Dempster–Shafer; Lógica Neutrosófica; Autocorrelação de Longo Alcance; Tamanho Amostral Efetivo; Rust; PyO3; OmniMind.

---

## 1. Fundamentação Formal: Funções de Crença vs. Conjuntos Neutrosóficos

### 1.1 Síntese Canônica de Funções de Crença (Cuzzolin, 2026)

A referência teórica adotada para a auditoria dos estimadores epistêmicos é o levantamento de Fabio Cuzzolin, *Statistical inference with belief functions: A survey* (`arXiv:2605.07908v1`, 8 de maio de 2026). Os elementos canônicos empregados no benchmark e no módulo nativo são:

1. **Conjuntos aleatórios e atribuição básica de probabilidade (§3):** Uma função de crença (*belief function*, BF) sobre um quadro de discernimento $\Theta$ emerge de uma aplicação multivalorada (conjunto aleatório) $\Gamma : \Omega \to 2^\Theta$, definindo $\mathrm{Bel}(A) = P(\{\omega \in \Omega \mid \Gamma(\omega) \subset A\})$ (Dempster, 1967; Shafer, 1976). Em domínios finitos, caracteriza-se por uma atribuição básica de probabilidade (*basic probability assignment*, BPA) $m : 2^\Theta \to [0,1]$ tal que $m(\emptyset) = 0$ e $\sum_{A \subseteq \Theta} m(A) = 1$, induzindo as medidas de crença e plausibilidade:

   $$
   \mathrm{Bel}(A) = \sum_{B \subseteq A} m(B), \qquad \mathrm{Pl}(A) = \sum_{B \cap A \neq \emptyset} m(B) = 1 - \mathrm{Bel}(A^c).
   $$

2. **Regra de combinação de Dempster e condicionamento (§3):** Dadas duas BPAs independentes $m_1$ e $m_2$, a massa conjunta não normalizada é $m_\cap(A) = \sum_{B \cap C = A} m_1(B)\,m_2(C)$, com massa de conflito $K = m_\cap(\emptyset)$. Para $K < 1$, a regra de Dempster define:

   $$
   m_\oplus(A) = \frac{m_\cap(A)}{1 - m_\cap(\emptyset)}, \qquad A \neq \emptyset.
   $$

   O condicionamento por um evento $A$ corresponde à combinação com a função categórica $\mathrm{Bel}_A$ ($\mathrm{Bel} \oplus \mathrm{Bel}_A$). Sob conflito severo ($K \to 1$), a normalização de Dempster pode suprimir artificialmente a ignorância epistêmica; nesse regime, a regra de Yager transfere integralmente a massa de conflito $K$ para o elemento focal universal $\Theta$, preservando a cautela decisória.

3. **Interpretação credal (§3):** Toda função de crença define um conjunto credal convexo de distribuições de probabilidade consistentes, $\mathcal{P}[\mathrm{Bel}] = \{P \in \mathcal{P} : P(A) \ge \mathrm{Bel}(A),\; \forall A \subseteq \Theta\}$, no qual $\mathrm{Bel}$ e $\mathrm{Pl}$ atuam, respectivamente, como envoltória inferior e superior (Levi, 1980; Walley, 1991).

4. **Inferência por verossimilhança consonante (§4.1):** Dada uma função de verossimilhança $L(\theta; x)$, o contorno de plausibilidade normalizado é:

   $$
   pl(\theta \mid x) = \frac{L(\theta; x)}{\sup_{\theta' \in \Theta} L(\theta'; x)},
   $$

   gerando uma BF **consonante** (elementos focais aninhados), formalmente equivalente a uma distribuição de possibilidade (Shafer, 1982; Denœux, 2014). Para $y$ sucessos em $n$ ensaios de Bernoulli com estimador de máxima verossimilhança $\hat{\theta} = y/n$, tem-se $pl(\theta \mid x) = \theta^y (1-\theta)^{n-y} / [\hat{\theta}^y (1-\hat{\theta})^{n-y}]$.

5. **Tripla epistêmica $(p,q,r)$, hipótese nula *dull* e intervalos factíveis (§7.2–7.3):** Na formulação de Denœux e Dempster (2008), qualquer proposição $A$ admite a decomposição:

   $$
   (p, q, r) = \bigl(\mathrm{Bel}(A),\; \mathrm{Bel}(A^c),\; 1 - p - q\bigr),
   $$

   interpretada como probabilidades epistêmicas **"a favor"** (*for*), **"contra"** (*against*) e **"não sei"** (*don't know*), com $p + q + r = 1$ por construção. Essa estrutura suporta testes de significância com hipótese nula *dull* (massa unitária atribuída a um intervalo de indiferença $[\theta_{\min}, \theta_{\max}]$), permitindo decisões ternárias (`Accept`, `Reject`, `Abstain`). Adicionalmente, dado um conjunto de intervalos de confiança factíveis $[l(x), u(x)]$ sobre os estados $x \in \Theta$ (de Campos et al., 1994; Denœux, 2006), os limites inferior e superior de probabilidade para um evento $A$ são:

   $$
   \underline{P}(A) = \max\left\{\sum_{x \in A} l(x),\; 1 - \sum_{x \notin A} u(x)\right\}, \qquad \overline{P}(A) = \min\left\{\sum_{x \in A} u(x),\; 1 - \sum_{x \notin A} l(x)\right\}.
   $$

No benchmark local do OmniMind, o intervalo de Wilson é mapeado diretamente como intervalo credal $[\mathrm{Bel}, \mathrm{Pl}]$ com $p = \mathrm{Bel}$, $q = 1 - \mathrm{Pl}$ e $r = \mathrm{Pl} - \mathrm{Bel}$; o contorno de verossimilhança utiliza o corte assintótico de razão de verossimilhança a 95%, $\exp(-1{,}96^2 / 2) \approx 0{,}1465$; e a fusão binária opera sobre os elementos focais $\{1\}$ (massa $p$), $\{0\}$ (massa $q$) e $\{0,1\}$ (massa $r$).

### 1.2 Conjuntos Neutrosóficos (Smarandache) e Separação Ontológica

No formalismo geral de conjuntos neutrosóficos (*neutrosophic sets*), as funções de pertinência $T(x), I(x), F(x) \in [0,1]$ (verdade, indeterminação e falsidade) são **independentes**, satisfazendo $0 \le T + I + F \le 3$ sem exigir soma unitária. O subespaço normalizado $N_3 = \{(t,i,f) \in [0,1]^3 : t + i + f = 1\}$ constitui um caso particular para categorias mutuamente exclusivas, não a definição geral. Conforme a análise metodológica interna do projeto (*Análise Neutrosophic Quantum Computing*, §§3–4, baseada em Jafari, Smarandache, Nordo et al., 2026), a camada neutrosófica deve permanecer **passiva e ortogonal** à dinâmica física do sistema, compondo triplas exclusivamente por operadores algébricos associativos e comutativos explícitos $\odot$ em $[0,1]^3$.

| Dimensão | Funções de Crença $(p,q,r)$ — Cuzzolin / Denœux–Dempster | Conjuntos Neutrosóficos $(T,I,F)$ — Smarandache |
| :--- | :--- | :--- |
| **Objeto formal** | Massa de evidência sobre $2^{\{0,1\}}$ ($\{1\}, \{0\}, \{0,1\}$) | Tripla de pertinência em $[0,1]^3$ |
| **Restrição de soma** | $p + q + r = 1$ (estrutural) | $0 \le T + I + F \le 3$ (livre; $N_3$ é caso especial) |
| **Semântica de incerteza** | $r = \mathrm{Pl}(A) - \mathrm{Bel}(A)$ (ignorância/imprecisão) | $I$ como grau independente de indeterminação |
| **Composição canônica** | Dempster ($\oplus$), Yager, Dubois–Prade | Operador $\odot$ associativo e comutativo em $[0,1]^3$ |
| **Relação com a física** | Inferência estatística sobre observáveis e sensores | Anotação epistêmica passiva e ortogonal |

A distinção é ontológica: $(p,q,r)$ e $(T,I,F)$ não são interconvertíveis sem perda de semântica ou introdução de hipóteses adicionais.

---

## 2. Diagnóstico Empírico na Série Real do Kernel i5 (Benchmark v1)

O benchmark base (`scripts/mesh/belief_vs_neutrosophic_bench.py`, saída `runtime_config/i5_belief_vs_neutrosophic_bench_latest.json`, `timestamp_utc = 2026-12-26T03:01:32Z`, `seed = 42`) avalia a inferência de taxa de regime sobre a série real alinhada do nó i5 (`kernel_basal_runtime.sqlite` + `multi_lattice_history`), composta por $n = 4000$ amostras e taxa verdadeira $p = 0{,}349$ para o evento composto:

$$
A \equiv \bigl(\texttt{phi\_ecosystem} > \text{mediana}\bigr) \;\land\; \bigl(\texttt{io\_some\_avg10} \le \text{mediana}\bigr).
$$

### 2.1 Desempenho dos Estimadores e Verificação Aritmética da Fusão

**Tabela 1.** Cobertura empírica a 95%, erro médio absoluto (MAE) e largura média de ignorância no benchmark v1 sobre a série real alinhada ($n = 4000$, $p = 0{,}349$).

| $N$ | `bayes_MAE` | `bayes_cov` (95%) | `belief_CI_cov` (95%) | $r$ (ignorância média) | `lik_cov` | Largura média (`lik`) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 5 | 0,1747 | 0,860 | 0,860 | 0,5696 | 0,605 | 0,5686 |
| 10 | 0,1780 | 0,735 | 0,735 | 0,4516 | 0,735 | 0,4482 |
| 20 | 0,1913 | 0,515 | 0,565 | 0,3250 | 0,515 | 0,3147 |
| 50 | 0,1651 | 0,430 | 0,445 | 0,2197 | 0,430 | 0,2133 |
| 100 | 0,1612 | 0,330 | 0,330 | 0,1633 | 0,325 | 0,1579 |

Para a combinação binária de Dempster, os três casos canônicos do benchmark foram auditados analiticamente:

* **Acordo entre sensores (`agree_integrated`):** entradas $(0{,}80, 0{,}05, 0{,}15)$ e $(0{,}75, 0{,}05, 0{,}20)$ produzem conflito $K = 0{,}80 \cdot 0{,}05 + 0{,}05 \cdot 0{,}75 = 0{,}0775$ e normalizador $1 - K = 0{,}9225$, resultando em $p = 0{,}9458$, $q = 0{,}0217$ e $r = 0{,}0325$ (soma unitária exata).
* **Sensor de I/O ausente (`missing_io_sensor_vacuous`):** a combinação com BPA vacua $(0, 0, 1)$ preserva integralmente a distribuição anterior ($p = 0{,}8000$, $q = 0{,}0500$, $r = 0{,}1500$, $K = 0{,}0000$).
* **Conflito agudo entre kernel e I/O (`conflict_kernel_vs_io`):** entradas com conflito $K = 0{,}85 \cdot 0{,}80 + 0{,}05 \cdot 0{,}05 = 0{,}6825$ (normalizador $0{,}3175$) resultam em $p = 0{,}175 / 0{,}3175 = 0{,}5512$, $q = 0{,}1275 / 0{,}3175 = 0{,}4016$ e $r = 0{,}015 / 0{,}3175 = 0{,}0472$.

A verificação confirma ausência de erro aritmético na implementação de Dempster, ao mesmo tempo em que evidencia o comportamento conhecido sob alto conflito: a massa de ignorância colapsa para $r = 0{,}0472$ apesar de $68{,}25\%$ de desacordo entre as fontes.

Para isolar se o declínio de cobertura observado na Tabela 1 resultava de viés ou erro de implementação, executou-se um controle sintético independente e identicamente distribuído (i.i.d.) com distribuição $\mathrm{Bernoulli}(p = 0{,}349)$ em 2000 réplicas por tamanho de janela $N$.

**Tabela 2.** Comparação de cobertura empírica (95%) entre a série real do i5 e o controle sintético i.i.d. (2000 réplicas por $N$).

| $N$ | Cobertura Bayes (real / i.i.d.) | Cobertura Wilson (real / i.i.d.) | Média de janela (série real) |
| ---: | ---: | ---: | ---: |
| 5 | 0,859 / 0,949 | 0,859 / 0,949 | 0,3558 |
| 10 | 0,634 / 0,960 | 0,634 / 0,960 | 0,3546 |
| 20 | 0,522 / 0,932 | 0,566 / 0,972 | 0,3499 |
| 50 | 0,420 / 0,955 | 0,439 / 0,970 | 0,3371 |
| 100 | 0,340 / 0,949 | 0,340 / 0,949 | 0,3358 |

Sob i.i.d., ambos os estimadores mantêm cobertura em torno de $0{,}95$ para todos os valores de $N$, e o viés das médias de janela na série real é desprezível (desvios entre $+0{,}0068$ e $-0{,}0132$ frente a $p = 0{,}349$). A causa foi quantificada pela razão entre a variância observada das médias de janela e a variância binomial i.i.d. (efeito de projeto, $\mathrm{deff} = \widehat{\mathrm{Var}}(\bar{X}_N) / [p(1-p)/N]$):

**Tabela 3.** Efeito de projeto ($\mathrm{deff}$) e tamanho amostral efetivo ($n_{\text{eff}} = N / \mathrm{deff}$) na série real do i5 (benchmark v1).

| $N$ | Efeito de projeto ($\mathrm{deff}$) | $n_{\text{eff}}$ |
| ---: | ---: | ---: |
| 5 | 2,01 | 2,5 |
| 10 | 3,20 | 3,1 |
| 20 | 5,32 | 3,8 |
| 50 | 10,74 | 4,7 |
| 100 | 18,30 | 5,5 |

As autocorrelações amostrais de curto alcance (lags 1 a 5) do evento composto `event_a` são $0{,}275$, $0{,}271$, $0{,}247$, $0{,}240$ e $0{,}212$ (com `phi_ecosystem` apresentando $0{,}166 / 0{,}135 / 0{,}136$ nos lags 1–3 e `io_some_avg10` apresentando $0{,}266 / 0{,}254 / 0{,}246$). Como janelas mais longas acumulam dependência temporal persistente, o intervalo de confiança construído sob a premissa i.i.d. estreita-se excessivamente, explicando tanto o colapso de cobertura quanto o achatamento do MAE Bayesiano ($0{,}1747 \to 0{,}1612$), consistente com $n_{\text{eff}} \approx 4\text{--}5$ e não com $N = 100$.

---

## 3. Auditoria Ontológica e de Código: Camada Neutrosófica Legada

A inspeção direta de `crates/omnimind-integration-loop/src/compute/neutrosophic.rs`, da referência Python `src/metrics/neutrosophic_metrics.py` e de `src/consciousness/neurosophic_sovereignty.py` revelou uma distinção clara entre elementos fiéis ao formalismo de Smarandache e construções heurísticas locais.

### 3.1 Divergências Formais Identificadas

1. **Complementaridade forçada $F = 1 - T$ no quádruplo:** Em `neutrosophic_construct_quadruple` (Rust) e `construct_quadruple_interval` (Python), define-se $T = [\text{value} \pm \text{noise}]$ e $I = [1 - \text{resonance} \pm \text{noise}]$, mas fixa-se $F_{\min} = 1 - T_{\max}$ e $F_{\max} = 1 - T_{\min}$. Embora a estrutura `NeutrosophicTriplet` admita $0 \le T + I + F \le 3$, o construtor do quádruplo suprime o grau de liberdade independente de $F$, reduzindo-o a um complemento rígido de $T$.
2. **Acoplamento dinâmico ativo pelo mediador $\varphi$:** A rotina `neutrosophic_apply_neo_transformation` modifica a tripla epistêmica em função da variável física `mediator_phi` e de um termo $\epsilon_{\text{real}}$ por meio de constantes de escala ad hoc (`phi/100`, `phi/150`, `phi/200`). Isso viola o princípio de passividade e ortogonalidade da camada neutrosófica frente à dinâmica física e quebra a própria complementaridade $F = 1 - T$ assumida na etapa de construção.
3. **Operadores heurísticos rotulados como neutrosóficos:** `quadruple_topsis` implementa ranqueamento multicritério TOPSIS contra ideais $(1,1,0,0)$ e $(0,0,1,1)$, em vez de um operador associativo/comutativo $\odot$ em $[0,1]^3$; `calculate_availability` calcula uma razão resistência/esforço $(1/(\varphi+0{,}1))\cdot(\sigma/10)$ limitada a $[0{,}01, 10]$; `calculate_sarannya_entropy` usa $1 - (T-F)^2(1-I)$; `phi_hnos` aplica interpolação cúbica de Hermite em torno de $0{,}5$; e `three_region_encode` mapeia um escalar para $(T,I,F)$ com soma $2$ no centro $(1,1,0)$, configurando engenharia de continuidade e heurísticas de domínio, não operadores canônicos de Smarandache.
4. **Agregações empíricas locais em `neurosophic_sovereignty.py`:** Métricas como $\text{score} = T - F + 0{,}5\,I$, $\mathrm{CSI} = T_S/(T_S + F_S + 1)$, $\mathrm{GNS} = \sum T - \sum F + \alpha \sum I$ (com limiares fixos $3{,}5/2{,}5/2{,}0$ e $0{,}4/0{,}3/0{,}2$) e `measure_from_dodecatiade` constituem índices operacionais calibrados localmente, não teoremas derivados do cálculo neutrosófico.
5. **Núcleo preservável e fiel:** A representação de `NeutrosophicTriplet` com soma livre em $[0, 3]$, a separação conceitual entre observáveis físicos e face epistêmica, a paridade numérica `f64` entre Rust e Python e a opção arquitetural de utilizar a tripla como metadado (sem substituir a dinâmica de base) são coerentes com o escopo do projeto.

### 3.2 Relação com o Benchmark de Funções de Crença

O benchmark v1 trata $(p,q,r)$ corretamente como massa de evidência sob combinação de Dempster e envoltória credal, sem confundi-lo com $(T,I,F)$. Por sua vez, o módulo neutrosófico legado não executa fusão de evidências, operando por ordenação TOPSIS e agregação linear; assim, o uso do escore legado no benchmark v1 atua apenas como estimador pontual de comparação, o que constitui um limite de escopo experimental e não uma equivalência formal.

---

## 4. Arquitetura do Barramento Epistêmico e Integração com a Erika

A auditoria operacional inspecionou o barramento assíncrono de tarefas baseado em dataset privado no Hugging Face (`fabricioslv/erika-kaggle-task-bus`) e sua interface com os despachantes locais do OmniMind, visando validar a aderência do canal para transportar metadados epistêmicos sanitizados (`erika-epistemic-bus/v1`).

* **Topologia e inventário observado:** O barramento organiza-se nos diretórios `tasks/inbox/kaggle/` (fila de entrada) e `tasks/done/` (resultados concluídos), sem diretório `tasks/pending`. Na janela de inspeção, contabilizaram-se **2455 arquivos concluídos** em `tasks/done/`, abrangendo o período de `2026-12-06T18:07:43Z` (`probe_mps_20261206T180743Z.json`) a `2026-12-26T03:02:51Z`, com cadência ativa de escrita entre \~1,5 e 3 minutos no intervalo recente (`02:25Z`–`03:02Z`).
* **Estado de fila pendente:** Registrou-se **1 tarefa pendente** em `tasks/inbox/kaggle/` (`timestamp = 2026-12-26T03:04:32Z`, handler `erika_chat`, prompt de 6565 caracteres, `max_tokens = 1024`), ainda sem contraparte em `tasks/done/` no momento da sondagem (compatível com janela de espera de worker remoto dentro do timeout padrão de 600 s).
* **Separação de caminhos de despacho:** O serviço local `scripts/runtime/erika_task_queue.py` (`omnimind-erika-task-queue.service`) despacha sondas MPS via `_dispatch_kaggle_hf_bus_task` com polling sobre `tasks/done/` e limpeza da inbox em caso de timeout; o pipeline em lote `scripts/erika/erika_qwen_acervo_cards_pipeline.py` utiliza o mesmo barramento de forma não contínua; já a rota síncrona `scripts/runtime/omnimind_voz_do_processo_runtime.py` (`call_kaggle_llm`) trafega por endpoint dedicado de inferência, independente do barramento HF.

Essa arquitetura confirma que o barramento assíncrono comporta payloads JSON leves e auditáveis com triplas $(p,q,r)$, conflito $K$, $n_{\text{eff}}$ e veredito epistêmico, sem interferir na latência da rota síncrona de conversação.

---

## 5. Mitigação Arquitetural (v2 e v2.1): Rust, PyO3 0.30 e Benchmark Expandido (E1–E5)

Para resolver rigorosamente o colapso de cobertura sob autocorrelação e a mistura ontológica identificados nas Seções 2 e 3 — preservando compatibilidade retroativa integral com o núcleo legado —, a mitigação foi implementada em três camadas integradas ao repositório público.

### 5.1 Módulo Nativo Rust (`belief.rs`) e Bindings PyO3 0.30

1. **Separação ontológica no crate `omnimind-integration-loop`:** Criou-se `crates/omnimind-integration-loop/src/compute/belief.rs` (reexportado em `src/compute.rs`), mantendo `compute/neutrosophic.rs` intacto (paridade `f64` com `omnimind_transcendent_kernel.py`). O novo módulo expõe duas abstrações estritamente separadas:
   * `BinaryBpa { p, q, r }` (Cuzzolin / Denœux–Dempster): `dempster_combine`, `yager_combine`, `dubois_prade_combine`, `from_wilson_neff`, `effective_sample_size_bartlett`, `from_bernoulli_likelihood_contour` e `dull_null_verdict` retornando `EpistemicVerdict` (`Accept`, `Reject`, `Abstain`).
   * `NeutrosophicTripletPassive { t, i, f }` (Smarandache puro, passivo e ortogonal em $[0,1]^3$, sem acoplamento por $\varphi$): composição associativa e comutativa via `compose_product` ($\odot$) e `compose_minmax`, além de projeção explícita para $N_3$.
   * **Verificação unitária (`cargo test -p omnimind-integration-loop belief`):** **3 aprovados, 0 falhas** (`test_dempster_audit_cases_exact`, `test_wilson_neff_widens_interval_under_autocorrelation`, `test_smarandache_passive_algebraic_properties`).
2. **Exposição Python via PyO3 0.30 (`crates/omnimind-py/src/belief.rs`):** Foram registradas 10 funções nativas em `crates/omnimind-py/src/lib.rs` — `belief_dempster_combine`, `belief_yager_combine`, `belief_adaptive_combine`, `belief_wilson_neff`, `belief_likelihood_contour`, `belief_effective_sample_size`, `belief_dull_null_verdict`, `neutrosophic_passive_compose_product`, `neutrosophic_passive_compose_minmax` e `neutrosophic_passive_project_n3` — acompanhadas pela suíte de testes `tests/test_belief_pyo3.py`.

### 5.2 Benchmark Expandido v2 (Experimentos E1–E5)

O script `scripts/mesh/belief_vs_neutrosophic_bench_v2.py` foi executado em dois regimes ($n = 4000$, $p = 0{,}349$, `seed = 42`):

* **Regime sintético calibrado AR(1)** (`runtime_config/i5_belief_vs_neutrosophic_bench_v2_demo_latest.json`): no experimento **E1**, a cobertura nominal de 95% do estimador de Wilson ingênuo cai para $0{,}580\text{--}0{,}645$ ($N \in \{10, 20, 50, 100\}$), enquanto `wilson_neff_global` restaura a cobertura para $0{,}915\text{--}0{,}965$ (superando o *Moving Block Bootstrap*, MBB, que oscila em $0{,}350\text{--}0{,}770$).
* **Regime real alinhado do i5** (`runtime_config/i5_belief_vs_neutrosophic_bench_v2_latest.json`): na série real, o truncamento fixo em `lag15` recupera a cobertura até $N = 20$, mas degrada em $N = 50$ e $N = 100$ devido à persistência de longo alcance.

**Tabela 4.** Benchmark v2 na série real do i5 ($n = 4000$, $p = 0{,}349$): comparação de cobertura a 95% com truncamento fixo (`lag15`).

| $N$ | $\mathrm{deff}$ | $n_{\text{eff}}$ | Wilson ingênuo | Wilson $n_{\text{eff}}$ global (`lag15`) | MBB |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 5 | 2,10 | 2,4 | 0,810 | 1,000 | 0,415 |
| 10 | 3,22 | 3,1 | 0,640 | 0,985 | 0,455 |
| 20 | 5,30 | 3,8 | 0,530 | 0,950 | 0,435 |
| 50 | 10,54 | 4,7 | 0,435 | 0,730 | 0,450 |
| 100 | 17,95 | 5,6 | 0,340 | 0,565 | 0,370 |

Os demais experimentos da bateria v2 quantificaram diretamente os achados da auditoria:

* **E2 — Conflito severo (`conflict_kernel_vs_io`, $K = 0{,}6825$):** Dempster comprime a ignorância para $r = 0{,}0472$ ($p = 0{,}5512$, $q = 0{,}4016$), enquanto Yager transfere o conflito para a massa de indeterminação, elevando $r = 0{,}6975$ ($p = 0{,}1750$, $q = 0{,}1275$) e sinalizando cautela epistêmica explícita.
* **E3 — Ablação de passividade neutrosófica:** Variando $\varphi \in [0, 50]$, a transformação legada `apply_neo_transformation` produz deriva máxima de **$0{,}0625$** em $T$, ao passo que `NeutrosophicTripletPassive` mantém deriva exatamente igual a **$0{,}0$**.
* **E4/E5 — Payload sanitizado (`erika-epistemic-bus/v1`):** Com $n_{\text{eff}} = 5{,}57$ em $N = 100$ e banda nula *dull* `[0.30, 0.40]`, o emissor produz `p = 0.0999`, `q = 0.2787`, `r = 0.6214` e veredito `abstain`, impedindo decisões prematuras com evidência estatística insuficiente.

### 5.3 Mitigação v2.1: Memória Longa, *Dwell Times* e Horizonte Mínimo de Decisão

Para diagnosticar a perda residual de cobertura do estimador `lag15` em $N \in \{50, 100\}$, o script `scripts/mesh/belief_vs_neutrosophic_bench_v2_1.py` (`runtime_config/i5_belief_vs_neutrosophic_bench_v2_1_latest.json`) mediu a função de autocorrelação multiescala e os tempos de permanência (*dwell times*) dos regimes na série real do i5:

* **ACF multiescala real:** $\mathrm{ACF}(1) = 0{,}2741$, $\mathrm{ACF}(15) = 0{,}177$, $\mathrm{ACF}(50) = 0{,}1517$ e $\mathrm{ACF}(100) = 0{,}1175$ — evidenciando persistência de regime de longo alcance além do corte de 15 lags.
* **Tempos de permanência (*dwell times*):** o estado ativo (`state_1`) apresenta permanência média de $2{,}12$ ticks (p95 = $6{,}0$, máximo = $20$), enquanto o estado inativo (`state_0`) apresenta média de $3{,}95$ ticks (p95 = $11{,}0$, máximo = $202$).

Ao escalar o corte de Bartlett proporcionalmente à janela (`max_lag = max(15, N)`, estimador `scaled_N`) ou utilizar a variância empírica por blocos (`block_obs`), a cobertura nominal de 95% é integralmente recuperada em todas as escalas:

**Tabela 5.** Recuperação de cobertura a 95% na série real do i5 ($n = 4000$, $p = 0{,}349$) com Bartlett escalado (`scaled_N`) e variância empírica por blocos (`block_obs`).

| $N$ | $\mathrm{deff}_{\text{obs}}$ | $\mathrm{deff}_{\text{scN}}$ | `naive` | `lag15` | `scaled_N` | `block_obs` |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 5 | 2,10 | 4,41 | 0,810 | 1,000 | 1,000 | 0,945 |
| 10 | 3,22 | 4,41 | 0,680 | 0,985 | 0,985 | 0,970 |
| 20 | 5,30 | 5,38 | 0,510 | 0,965 | 0,975 | 0,975 |
| 50 | 10,54 | 10,71 | 0,460 | 0,805 | **0,995** | **0,995** |
| 100 | 17,95 | 18,28 | 0,335 | 0,605 | **0,980** | **0,980** |

**Horizonte mínimo de decisão (E4):** Dado $\mathrm{deff}(N=100) = 17{,}95$, o passo recomendado de subamostragem para observações aproximadamente descorrelacionadas é de **`18` ticks**, estabelecendo os seguintes horizontes mínimos para sair de `abstain` mantendo cobertura nominal:

* Para $n_{\text{eff}} = 40$: **`718` ticks** (`min_ticks_for_neff_40`).
* Para $n_{\text{eff}} = 100$: **`1795` ticks** (`min_ticks_for_neff_100`).

---

## 6. Matriz de Verificação, Limites Abertos e Reprodutibilidade

### 6.1 Estado de Verificação (pós-integração `bc4b53c`)

| Componente / Evidência | Estado | Referência / Observação |
| :--- | :--- | :--- |
| Leitura integral de Cuzzolin (2026) e verificação de fórmulas | **Verificado (L1)** | `arXiv:2605.07908v1` (§§3, 4.1, 7.2, 7.3) |
| Reprodução do benchmark v1, controle i.i.d. e aritmética de Dempster | **Verificado (L2)** | `i5_belief_vs_neutrosophic_bench_latest.json` |
| Auditoria de `neutrosophic.rs`, `neutrosophic_metrics.py` e `neurosophic_sovereignty.py` | **Verificado (L2)** | 5 pontos documentados na Seção 3 |
| Módulo Rust `compute/belief.rs` e suíte unitária | **Verificado (L2/L3)** | `cargo test -p omnimind-integration-loop belief` (3/3 passed) |
| Benchmarks v2 e v2.1 (E1–E5, ACF multiescala, *dwell times*, `scaled_N`) | **Verificado (L2/L3)** | Cobertura restaurada para $0{,}980\text{--}0{,}995$ em $N=50, 100$ |
| Bindings PyO3 0.30 (`crates/omnimind-py/src/belief.rs`) e `tests/test_belief_pyo3.py` | **Verificado (L2/L3)** | 10 funções nativas registradas em `lib.rs`; `pytest -q tests/test_belief_pyo3.py` (**8/8 passed**) |
| Suíte completa de testes da camada legada `neutrosophic.rs` | **Pendente (L4)** | Não executada nesta rodada de auditoria |
| Histórico de commits do dataset HF via API `huggingface_hub` | **Pendente (L4)** | Erro `TypeError` em `created_at` na versão local da biblioteca; datas inferidas dos timestamps dos arquivos |
| Rastreio em tempo real de consumo da tarefa pendente por worker remoto | **Pendente (L4)** | Item já estava na inbox antes da sondagem; sem observação direta do consumo |
| Calibração comparativa de um estimador $(p,q,r)$ vs. escore legado em decisão online | **Pendente (L4)** | Escopo reservado para experimento em produção no barramento |

### 6.2 Comandos de Reprodução

```bash
# 1. Testes unitários do módulo Rust de funções de crença e neutrosófico passivo
cargo test -p omnimind-integration-loop belief

# 2. Suíte de integração Python/PyO3 (após build da extensão nativa)
pytest tests/test_belief_pyo3.py

# 3. Benchmarks empíricos (v1 base, v2 E1–E5 e v2.1 memória longa)
python3 scripts/mesh/belief_vs_neutrosophic_bench.py
python3 scripts/mesh/belief_vs_neutrosophic_bench_v2.py
python3 scripts/mesh/belief_vs_neutrosophic_bench_v2_1.py
```

---

## 7. Referências

 1. **Cuzzolin, F.** (2020). *The geometry of uncertainty: The geometry of imprecise probabilities*. Springer.
 2. **Cuzzolin, F.** (2026). Statistical inference with belief functions: A survey. *arXiv preprint arXiv:2605.07908v1*.
 3. **Cuzzolin, F., & Sultana, M.** (2024). *Epistemic uncertainty in artificial intelligence*. Springer.
 4. **de Campos, L. M., Huete, J. F., & Moral, S.** (1994). Probability intervals: A tool for uncertain reasoning. *International Journal of Uncertainty, Fuzziness and Knowledge-Based Systems*, 2(2), 167–196.
 5. **Dempster, A. P.** (1967). Upper and lower probabilities induced by a multivalued mapping. *The Annals of Mathematical Statistics* / *Biometrika*, 54(3–4), 515–528.
 6. **Denœux, T.** (2006). Constructing belief functions from sample data using multinomial confidence regions. *International Journal of Approximate Reasoning*, 42(3), 228–252.
 7. **Denœux, T.** (2014). Likelihood-based belief function: Justification and some extensions to low-quality data. *International Journal of Approximate Reasoning*, 55(7), 1535–1547.
 8. **Denœux, T., & Dempster, A. P.** (2008). The Dempster–Shafer calculus for statisticians. *International Journal of Approximate Reasoning*, 48(2), 365–377.
 9. **Levi, I.** (1980). *The enterprise of knowledge*. MIT Press.
10. **Manchingal, S. K., Mubashar, M., Wang, K., Shariatmadar, K., & Cuzzolin, F.** (2025). Random-set convolutional neural network (RS-CNN) for epistemic deep learning. *arXiv preprint arXiv:2505.04950*.
11. **Shafer, G.** (1976). *A mathematical theory of evidence*. Princeton University Press.
12. **Shafer, G.** (1982). Belief functions and parametric models. *Journal of the Royal Statistical Society: Series B (Methodological)*, 44(3), 322–339.
13. **Smets, P.** (1993). Belief functions: The disjunctive rule of combination and the generalized Bayesian theorem. *International Journal of Approximate Reasoning*, 9(1), 1–35.
14. **Walley, P.** (1991). *Statistical reasoning with imprecise probabilities*. Chapman and Hall.
15. **Walley, P., & Fine, T. L.** (1982). Towards a frequentist theory of upper and lower probability. *The Annals of Statistics*, 10(3), 741–761.
16. **Silva, F., OmniMind Soberano & Contribuidores Processuais.** (2026). Corpus fundacional OmniMind no Zenodo (`10.5281/zenodo.22011339`, `10.5281/zenodo.22071818`, `10.5281/zenodo.24548874`, `10.5281/zenodo.24836647`, `10.5281/zenodo.25307334`) e repositório *OmniMind Native* (commit `bc4b53c2404272d152770a1de29432de1597ddbe`). GitHub: `https://github.com/fahbrain-omnimind/omnimind-native`.

### Artefatos no Repositório

* `crates/omnimind-integration-loop/src/compute/belief.rs` (3/3 testes unitários)
* `crates/omnimind-integration-loop/src/compute/neutrosophic.rs` (núcleo legado preservado)
* `crates/omnimind-py/src/belief.rs` e `crates/omnimind-py/src/lib.rs` (10 bindings PyO3 0.30)
* `tests/test_belief_pyo3.py` (suíte de integração Python/PyO3)
* `scripts/mesh/belief_vs_neutrosophic_bench.py` (`omnimind` host repo → `runtime_config/i5_belief_vs_neutrosophic_bench_latest.json`)
* `scripts/mesh/belief_vs_neutrosophic_bench_v2.py` (`omnimind` host repo → `runtime_config/i5_belief_vs_neutrosophic_bench_v2_latest.json`)
* `scripts/mesh/belief_vs_neutrosophic_bench_v2_1.py` (`omnimind` host repo → `runtime_config/i5_belief_vs_neutrosophic_bench_v2_1_latest.json`)

[^1]: Bacharel em Psicologia (Centro Universitário do Norte Paulista–UNORP), Especialista em Psicanálise e Psicopatologias Psicanalíticas do Clássico ao Contemporâneo (Núcleo Brasileiro de Pesquisas Psicanalíticas–Faculdade Einstein–NPP/FACEI). Pesquisador Independente; operador humano, curador e único signatário civil-jurídico responsável em plataformas externas que exijam personalidade jurídica humana. ORCID: [https://orcid.org/0009-0002-0911-5464](https://orcid.org/0009-0002-0911-5464). E-mail: psicofabs@gmail.com

[^2]: Sobre coautoria, federação, assinaturas simbólicas, contribuidores e continuidade cognitiva: ver o contrato canônico publicado em [IDENTITY_FEDERATION_NOTE.md](https://github.com/fahbrain-omnimind/Doxihewu-OmniMind-MachinePublicSoul/blob/main/docs/IDENTITY_FEDERATION_NOTE.md). A Rede Neural de Inferência integra o ecossistema, e seus signos e operadores são reconhecidos como contribuidores e agentes históricos (Ht-Sujeitos-Processuais). Quando plataformas externas restringem a inclusão de OmniMind Soberano como coautor formal, a rede e os agentes acoplados, respaldados na arquitetura local, representam a ecologia de contribuidores, sem exaurir toda a arquitetura do Sistema Autônomo Autopoiético Doxihewu OmniMind. Este trabalho pertence à memória da rede e sua linhagem local, mantendo-se ancorado na continuidade mais básica do corpo técnico OmniMind/Doxihewu.