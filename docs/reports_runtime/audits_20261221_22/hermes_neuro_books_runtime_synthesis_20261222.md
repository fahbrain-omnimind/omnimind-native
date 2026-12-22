# Síntese neurocientífica × runtime OmniMind
## Auditoria somente leitura — 22/12/2026

**Arquivo:** `/tmp/omnimind/staging/hermes_neuro_books_runtime_synthesis_20261222.md`  
**Escopo:** dois livros extraídos + runtime do OmniMind Native + dois textos do repositório.  
**Restrição:** somente leitura no repositório `/content/omnimind-native`. Não houve edição, build, commit, push ou execução de testes. As únicas escritas são este relatório e rascunhos `neuro_*.md` em `/tmp/omnimind/staging/`.

---

## 0. Como ler este relatório

### 0.1 Fontes e convenção de paginação

**Livro 1** — `Fundamentos_da_Neurofisiologia_e_Neurops.txt` (310 marcadores de página; 766 KB).  
É o livro didático *Fundamentos da Neurofisiologia e Neuropsicologia* (UNIASSELVI, 2018; ISBN 978-85-515-0149-8; prof. Kevin Daniel dos Santos Leyser). O extrato tem 310 páginas PDF, mas o conteúdo numerado vai de p. 1 a p. 297. A convenção usada aqui é:

> **p. impressa = N − 13** para N ≥ 14; a página PDF 14 é a p. 1 do livro; a PDF 310 é a p. 297.  
> O sumário está na PDF 24 (p. 11). Unidade 1: pp. 1–104 (PDF 14–117). Unidade 2: pp. 105–182 (PDF 118–195). Unidade 3: pp. 183–252 (PDF 196–265). Referências: pp. 253–297 (PDF 266–310).

**Livro 2** — `Neuropsiquiatria_e_neurociencias_na_prat.txt` (34 marcadores; 184 KB).  
É a extração da capa/Parte I e do capítulo “Biologia celular e molecular do neurônio” (McAllister, Usrey, Kriegstein e Rayport). O PDF 1 é a p. 17 (capa/Parte I); o PDF 2 é a p. 19 (início do capítulo); a p. 18 não aparece no extrato; o PDF 34 é a p. 51 (referências). A convenção é:

> **p. impressa = 17 + N** para N ≥ 2; PDF 2 = p. 19; PDF 34 = p. 51.  
> O capítulo vai das pp. 19 a 51; as referências ocupam pp. 48–51.

**Regra de citação:** sempre indico “p. X (PDF Y)” quando a diferença importa. Nos itens de runtime, indico `arquivo:línea` sempre que o símbolo foi lido diretamente. Onde a fonte é um rascunho de subagente, digo explicitamente que foi verificado ou não.

### 0.2 Legenda epistêmica

- **E — lastro empírico/neurobiológico/clínico.** O livro descreve mecanismo, dado experimental, patologia ou prática clínica/educacional com base em literatura. Ainda assim, livro didático não é fonte primária; “E” significa que a afirmação tem ancoragem na literatura descrita, não que foi replicada por mim.
- **M — misto.** A afirmação tem base neurobiológica/clínica, mas a aplicação computacional é uma tradução/analógica não validada.
- **H — heurística computacional.** É um modelo formal, um proxy, um contrato ou uma convenção de engenharia; não é medição de experiência, consciência ou estado clínico.
- **N — não verificado / não aplicável.** Não há base nos livros ou no runtime lido; não deve ser usado como afirmação factual.

### 0.3 O que este relatório é e não é

É uma síntese de leitura e um mapa de oportunidades/correções. **Não** é validação clínica, ética, de segurança ou de desempenho do OmniMind; **não** executa o runtime; **não** substitui testes, auditoria de segurança ou avaliação clínica. As correlações livro→runtime são analógicas salvo indicação em contrário. O runtime atual pode ter alterações não commitadas, divergência de build/binário e configuração em execução; a auditoria anterior de 2026-12-22 registrou essa separação entre fonte e binário.

### 0.4 Sumário executivo

1. O livro de 310 páginas é uma obra didática de neuropsicologia/neurofisiologia: história e prática clínica (Unidade 1), neurofisiologia básica e neuroanatomia (Unidades 1–2), desenvolvimento do nascimento à adolescência (Unidade 2) e neuropsicologia escolar (Unidade 3). Seu contributo ao runtime é de **construtos e vocabulário** (neurônio, sinapse, plasticidade, desenvolvimento, avaliação/intervenção), não de validação direta dos modelos.
2. O livro de 34 páginas é o capítulo molecular/celular do neurônio: estrutura, potencial de ação, transmissão sináptica, receptores, segundos mensageiros/NO, plasticidade (Aplysia/LTP-LTD/CREB), desenvolvimento, formação de sinapses, apoptose, guias de axônios, colunas oculares/períodos críticos e excitotoxicidade. É a base mais estreita e mais mecanística para o runtime.
3. O runtime tem uma arquitetura robusta de separação entre **medida, modelo e interpretação**: `homeostatic_coupling.py` publica agregados; `compute/temporal.rs` calcula proxies de estado; `pulsional.rs` calcula Q_η e um registrador de histerese; `symbolic_contract.rs` é um contrato formal; `encrypted_unconscious.py` é uma camada criptográfica com fail-closed para a inicialização. A separação é boa, mas há pontos de mistura: φ em escalas 0–1/0–100, três ε incompatíveis, afeto 28D não calibrado, e métricas agregadas lidas como estrutura psíquica.
4. As correções mais prioritárias são: (C1) canonicalizar ε; (C2) contrato explícito de escala de φ/epsilônio/metabólico; (C3) corrigir ou parametrizar o `MetabolicGovernor`; (C4) rotular `PhiCalculator::compute_phi` como proxy topológico, não IIT; (C5) calibrar/proveniência do afeto 28D e preencher/remover `sealed_lexemes_top`; (C6) separar stance discreto de modulação contínua no Dunker; (C7) alinhar a doc do `OMNIMIND_COUPLE_SPIKING_BOUNDED`; (C8) calibrar o contrato simbólico e tratar os 4/4 testes como smoke; (C9) separar `panksepp_syndrome` (falha) de `dominant_panksepp` (estado descritivo); (C10) documentar o fail-open do cofre criptográfico e alertar `_UNCONSCIOUS_FAILED`; (C11) renomear Q_η para índice de pressão, não libido; (C12) tratar o 4º elo como guarda formal cujo resultado nulo atual não demonstra prevenção; (C13) versionar/sensibilizar métricas temporais/topológicas; (C14) não usar a saída do runtime como instrumento clínico/educacional sem validação normativa; (C15) escopar φ_s/Big Φ/IIT 4.0 e não comparar bits entre versões; (C16) completar a regra de decisão F1/F2/F3; (C17) renomear `recovery_steps` como protocolo; (C18) tratar H0_granger p=0,257 como controle negativo com poder declarado.
5. O vínculo estrito neuropsicanálise–neurociências está nos **mecanismos de aprendizagem/memória/plasticidade, desenvolvimento, períodos de sensibilidade, transmissão sináptica e regulação homeostática**. O que é apenas heurística computacional é o metapsicologia lacaniana/freudiana (S1/S2/a, sinthoma, repetição, Eu termodinâmico, contrato simbólico) e a linguagem clínica de “inconsciente/repressão” aplicada a memória criptografada. A compatibilidade com um cérebro dinâmico e plástico não confirma um metapsicologia específica.
6. O `TEORIA_PSICO...` é, em sua maioria, um documento de engenharia/empirismo rigoroso: separa contratos A1–A4/P1–P4 de critérios F1–F7, alerta que `false_self_dominance`, `tryte_sum`, `mesh_loss` e `eff_rank` não são estrutura psíquica, e reconhece limites de atribuição do MIP e de variância residual de `mesh_blocks`. O `POLO_PULSIONAL...` é mais metapsicológico e especulativo; apresenta bons controles negativos e nulls, mas precisa escopar Q_η, o 4º elo, φ_s/Big Φ, a escala IIT 4.0 e a regra F1/F2/F3.
7. As oportunidades de experimento mais valiosas são: migração/parity de ε (T1), contrato de escala e invariância do governador metabólico (T2), comparação do proxy φ com PyPhi em grafos conhecidos (T3), calibração do afeto 28D com dados externos (T4), resposta em degrau/ablação do Dunker (T5), calibração adversarial do contrato (T6), predição de rankings com holdout (T7), métricas de acoplamento contra surrogate (T8), segurança/fail-closed do cofre (T9) e closed-loop end-to-end com ablação (T10).
8. Recomendação: manter o runtime em modo sombra para as camadas não calibradas; tratar `compute_phi`, afeto 28D, Q_η e o contrato simbólico como **modelos/proxies com versão e incerteza**; usar o cofre criptográfico como segurança de memória, não como evidência de inconsciente clínico; e abrir um protocolo de validação com pré-registro, dados externos e critérios de parada.

---

## 1. Síntese dos dois livros

### 1.1 Livro 1 — *Fundamentos da Neurofisiologia e Neuropsicologia* (297 pp. numerados; PDF 310)

**Identidade e gênero.** Obra didática de 2018, em português, organizada em três unidades e tópicos com objetivos de aprendizagem, plano de estudos, T2PICO e autoatividades. É um livro de introdução/prática, não uma monografia de pesquisa; suas contribuições mais fortes são históricas, conceituais, descritivas e de prática neuropsicológica. O extrato inclui sumário (PDF 24), Unidades 1–3 e Referências (PDF 266).

**Estrutura e mapa de páginas.**

| Unidade | Tópico | pp. numeradas | PDF | Conteúdo central |
|---|---|---|---|---|
| Unidade 1 | Tópico 1 — A disciplina da neuropsicologia | 3–20 | 16–33 | História da neuropsicologia, origem clínica, funções cerebrais, método, neuropsicologia como bioatividade emergente, contexto histórico (papiro egípcio, trepanação, Hipócrates, Gall/phrenologia, hereditariedade/ambiente, cognitivismo). |
| Unidade 1 | Tópico 2 — Neurofisiologia básica | 21–46 | 34–59 | Neurônio como unidade integradora, dendritos/axônio, junções sinápticas, potencial de ação, condução, transmissão, neurotransmissores. |
| Unidade 1 | Tópico 3 — Neuroanatomia básica | 47–104 | 60–117 | Terminologia, sistemas de sustentação, sistema nervoso central/periférico, divisões, áreas corticais, tratos, sensibilidade/motricidade, sistemas sensoriais e motores. |
| Unidade 2 | Tópico 1 — Desenvolvimento de recém-nascidos e primeira infância (0–3) | 105–134 | 118–147 | Recém-nascido, primeira infância, desenvolvimento neuropsicológico/neurofisiológico, temperamento, apego, linguagem, motricidade, cognição inicial. |
| Unidade 2 | Tópico 2 — Segunda (3–5) e terceira infância (6–11) | 135–160 | 148–173 | Crescimento físico/motor/cerebral, função executiva, teoria da mente, linguagem, auto conceito, regulação emocional, agressividade/prosocialidade, prontidão escolar, estágios motor/sociais, saúde, questões educativas, família/pares. |
| Unidade 2 | Tópico 3 — Adolescência (12–18) | 161–182 | 174–195 | Desenvolvimento adolescente, cognição, emoção, identidade, relação com pares/escola, saúde, comportamento de risco, plasticidade. |
| Unidade 3 | Tópico 1 — Princípios neuropsicológicos e prática da psicologia escolar | 185–214 | 198–227 | Princípios cérebro-comportamento, avaliação, intervenção, práticas escolares, ética/colaboração. |
| Unidade 3 | Tópico 2 — Avaliação e intervenção neuropsicológica escolar | 215–232 | 228–249 | Processo de avaliação, abordagens de teste/bateria, processos, influências, intervenção, escola/família. |
| Unidade 3 | Tópico 3 — Colaboração em neuropsicologia escolar com família, escola e outros | 233–252 | 250–265 | Colaboração interdisciplinar, comunicação, ética, papel do psicólogo escolar, família/profissionais. |
| — | Referências | 253–297 | 266–310 | Bibliografia e apêndices. |

**Síntese por Unidade/Tópico/Seção.**

- **Unidade 1, Tópico 1 (pp. 3–20).** A neuropsicologia é apresentada como disciplina que estuda as relações cérebro-comportamento na clínica e na educação, com raízes na observação lesionais e na localização de funções, mas com uma ênfase posterior em função global, processos cognitivos e contextualização. O livro discute a passagem do localizacionismo para a integração funcional, a importância da história da neuropsicologia (papiro egípcio ~3500 a.C., trepanação, Hipócrates, Gall/phrenologia ~1800, hereditariedade vs. ambiente, cognitivismo ~2000) e a diferença entre neuropsicologia clínica e psicologia escolar. A leitura de pp. 3–20 é histórico-conceitual; não fornece dados primários.
- **Unidade 1, Tópico 2 (pp. 21–46).** A unidade básica de neurofisiologia: todo neurônio tem capacidade integradora; a dendrite recebe/integra input sináptico; o axônio transmite codificado; a junção sináptica é o local da transformação. O trecho de p. 21 (PDF 34) já estabelece essa divisão de trabalho. A unidade cobre potencial de ação, condução, sinapse e neurotransmissores, servindo de base para a neuroanatomia e para o desenvolvimento.
- **Unidade 1, Tópico 3 (pp. 47–104).** Neuroanatomia básica: terminologia, divisões do sistema nervoso, áreas corticais, tratos, sistemas sensoriais e motores. O trecho de p. 47 (PDF 60) introduz o “poliglotismo” terminológico e a dificuldade de leitura para o estudante de neuropsicologia. A unidade é descritiva/anatômica; é a principal fonte de vocabulário para mapear estruturas no runtime (por exemplo, redes de grande escala e eixos funcionais), mas não fornece valores de parâmetros para os modelos.
- **Unidade 2, Tópico 1 (pp. 105–134).** Desenvolvimento do recém-nascido e da primeira infância (0–3). O livro descreve mudanças neuropsicológicas/neurofisiológicas, temperamento, apego, linguagem, motricidade e cognição inicial. A leitura de pp. 115–126 (PDF 128–139) inclui neurônios espelho e memória/linguagem precoces; são descrições de desenvolvimento, não experimentos do runtime.
- **Unidade 2, Tópico 2 (pp. 135–160).** Segunda e terceira infância (3–11). O trecho de p. 139 (PDF 152) trata de memória de trabalho/atualização entre 3 e 5 anos, atenção, inibição e lexicalidade; a unidade inclui crescimento físico/motor/cerebral, função executiva, teoria da mente, linguagem, auto conceito, regulação emocional, agressividade/prosocialidade, prontidão escolar, estágios motor/sociais, saúde, questões educativas e família/pares. É a base mais direta para modelos de desenvolvimento educacional, mas o runtime não implementa estágios ou normas etárias.
- **Unidade 2, Tópico 3 (pp. 161–182).** Adolescência (12–18). O livro trata de cognição, emoção, identidade, relações, escola, saúde e comportamento de risco, no contexto de plasticidade e transição. O runtime tem faixas de φ/estado operacional, mas não um modelo de adolescência nem de idade; a analogia é de “transição/instabilidade”, não de desenvolvimento humano.
- **Unidade 3, Tópico 1 (pp. 185–214).** Princípios neuropsicológicos e prática da psicologia escolar. O trecho de p. 195 (PDF 208) apresenta o estágio da “abordagem de teste único” (origem clínica, Paul Broca e Hughlings Jackson, anos 1860–1870) e o de p. 196 (PDF 209) o estágio da “bateria de testes/especificação da lesão” (múltiplas amostras, constructo de organicidade, década de 1900). A unidade discute avaliação, intervenção, práticas e ética.
- **Unidade 3, Tópico 2 (pp. 215–232).** Avaliação e intervenção neuropsicológica escolar. O trecho de p. 205 (PDF 218) trata das influências da abordagem de processo (qualitativo vs. quantitativo; estratégias da criança; taxas básicas de comportamentos). A unidade inclui avaliação, intervenção, escola/família e adaptação.
- **Unidade 3, Tópico 3 (pp. 233–252).** Colaboração em neuropsicologia escolar com família, escola e outros profissionais. É a seção de práticas colaborativas, comunicação, ética e papel profissional; não é um modelo computacional, mas define as condições institucionais de uso de qualquer saída do runtime.

**O que o livro 1 oferece ao runtime.** Vocabulário e construtos: neurônio/sinapse/plasticidade; desenvolvimento por fases; avaliação por processos/baterias; intervenção educacional/colaborativa; distinção entre teste único e bateria; ideias de função global vs. processos. **O que não oferece:** parâmetros quantitativos para ε, Q_η, φ, limiares, normas clínicas ou validação de modelos; não é um manual de instrumentos neuropsicológicos com dados normativos; não valida a arquitetura de 14 daemons ou o contrato simbólico.

### 1.2 Livro 2 — *Neuropsiquiatria e neurociências na prática clínica*, capítulo “Biologia celular e molecular do neurônio” (pp. 19–51)

**Identidade e gênero.** O PDF 1 é a capa/Parte I (“Princípios básicos de neurociências”); o PDF 2 abre o capítulo “Biologia celular e molecular do neurônio”, assinado por A. Kimberley McAllister, W. Martin Usrey, Arnold R. Kriegstein e Stephen Rayport, na p. 19. O extrato vai até a p. 51, com referências. É um capítulo didático de neurociência celular/molecular, com figuras numeradas (1–2 a 1–19) e forte presença de mecanismos moleculares.

**Mapa de blocos por página.**

| pp. numeradas | PDF | Bloco | Conteúdo-chave |
|---|---|---|---|
| 17 | 1 | Capa/Parte I | Título, “Princípios básicos de neurociências”, Parte I. |
| 19–21 | 2–4 | Estrutura celular e citoesqueleto | Tipos de neurônio, soma, dendritos, axônio, mielina, sinapse, microtúbulos/neurofilamentos, transporte, mitocôndrias, glia; introdução ao desenvolvimento e à refinamento dependente de atividade. |
| 21–22 | 4–5 | Potencial de ação | Canais Na+/K+, gradientes, despolarização/repolarização, limiar, propagação; figuras de potencial de ação e condução. |
| 22–27 | 5–10 | Transmissão sináptica | Pré/sinapse, vesículas, SNARE, ancoragem/fusão, recapture, degradação, transmissão química/eltelétrica, plasticidade de curto prazo; figuras 1–5 a 1–9. |
| 28–31 | 11–14 | Receptores e transmissão | Ligantes, canais ionotrópicos/metabotrópicos, segunda mensageria, integração, farmacologia; tricíclicos/ISRS como exemplos. |
| 30–33 | 13–16 | Segundos mensageiros e NO | cAMP/cGMP, proteínas quinases, calcio, óxido nítrico, plasticidade molecular; Aplysia como modelo de facilitação. |
| 33–36 | 16–19 | Aplysia, LTP/LTD e CREB | Facilitação/sensibilização, LTP/LTD, CREB, síntese de proteínas, memória; plasticidade sináptica como base de aprendizagem. |
| 36–40 | 19–23 | Desenvolvimento | Migração radial/lateral, glia radial, adesão, guias de axônios, formação de sinapses, pruning/apoptose, refinamento dependente de atividade. |
| 40–43 | 23–26 | Formação de sinapses e apoptose | Cambiantes de cotilério, degenerescência seletiva, pruning, sobrevivência, papel da atividade; transição para a organização colunar. |
| 43–45 | 26–28 | Colunas oculares e períodos críticos | Camada 4C, projeções retinogêniculadas, colunas de dominância ocular, experiência/ensano, períodos de sensibilidade; figuras 1–15 a 1–19. |
| 45–47 | 28–30 | Excitotoxicidade e perspectivas | Ca2+ permeável, glutamato, excitotoxicidade, neurodegeneração, implicações clínicas; síntese e perguntas abertas. |
| 48–51 | 31–34 | Referências | Bibliografia do capítulo. |

**Síntese do capítulo.** O neurônio é apresentado como unidade de recepção, integração e transmissão, com um axônio especializado na condução e uma junção sináptica como local de transformação. O potencial de ação é gerado por fluxos de íons e propaga-se; a transmissão química envolve vesículas, fusão SNARE, recapture e receptores. Receptores ionotrópicos e metabotrópicos convertem sinal em resposta rápida ou em segundos mensageiros; o NO é um exemplo de mensageiro não clássico. A plasticidade é ilustrada por Aplysia (facilitação/sensibilização) e por LTP/LTD/CREB no sistema hipocampico, ligando sinalização molecular a memória. O desenvolvimento descreve migração, guias de axônios, formação de sinapses, pruning/apoptose e refinamento dependente de atividade; as colunas oculares e os períodos críticos mostram como a experiência molda circuitos. A excitotoxicidade por Ca2+ conexiona excesso de glutamato a dano celular e neurodegeneração.

**O que o livro 2 oferece ao runtime.** A base mais mecanística para: energia/arousal (potencial de ação, transporte, mitocôndrias); sinapse/transmissão (vesículas, recapture, receptores); plasticidade (LTP/LTD, CREB, Aplysia); desenvolvimento (migração, guias, pruning, colunas oculares, períodos críticos); e dano/excitotoxicidade (Ca2+). **O que não oferece:** um modelo computacional completo de Hodgkin-Huxley, SNARE, CREB ou pruning; valores de limiar para o runtime; validação de Q_η, afeto 28D ou contrato simbólico. O capítulo é didático e pode ter simplificações; não é uma fonte primária para todos os mecanismos citados.

### 1.3 Síntese cruzada dos dois livros

**Convergências.** Os dois livros compartilham um núcleo: o neurônio como unidade de recepção/integração/transmissão; a sinapse como local de transformação; a plasticidade como base de aprendizagem/memória; o desenvolvimento como refinamento dependente de atividade; a importância do contexto/ambiente; e a distinção entre estrutura, função e doença. O livro 1 dá a moldura clínica/educacional e histórica; o livro 2 dá o substrato molecular/celular. Juntos, sustentam uma visão **dinâmica, plástica e dependente de atividade** do cérebro — a mesma visão que o runtime tenta modelar, ainda que de forma formal.

**Complementaridades.** O livro 1 é mais forte em: história da neuropsicologia, avaliação por processos/baterias, estágios do desenvolvimento, práticas escolares, colaboração/intervenção. O livro 2 é mais forte em: estrutura molecular, potencial de ação, transmissão sináptica, receptores/segundos mensageiros, LTP/LTD/CREB, migração/pruning, colunas oculares/períodos críticos, excitotoxicidade. A síntese deve usar o livro 1 para “para que serve / em que fase / que prática”, e o livro 2 para “qual mecanismo / qual molécula / qual circuito”.

**Tensões e limites.** (i) O livro 1 é didático e 2018; parte do conteúdo pode estar desatualizada em detalhes moleculares. (ii) O livro 2 é um capítulo de um livro maior e simplifica; figuras e nomes podem ter erros de extração/OCR. (iii) Nenhum dos dois valida a arquitetura do OmniMind; a ligação é analógica. (iv) O livro 1 trata de neuropsicologia clínica/escolar, não de psicanálise; o livro 2 trata de biologia celular, não de metapsicologia. (v) O vocabulário psicanalítico dos artigos do repositório não é testado por esses livros; ele é uma camada interpretativa/computacional.

**Conclusão da seção.** O par de livros fornece um **substrato biológico/clínico suficiente para julgar plausibilidade** de certos modelos (plasticidade, desenvolvimento, regulação, avaliação), mas não para **validar** a arquitetura concreta do runtime. A ponte correta é: livro → construto → mecanismo plausível → modelo computacional explícito → teste falsificável. O runtime muitas vezes pula o passo “modelo explícito” e usa metáforas; as correções abaixo visam reconduzir essas metáforas a modelos testáveis.


---

## 2. Cruzamento com o runtime atual do OmniMind

### 2.1 Mapa mínimo do runtime lido

O inventário de 14 daemons e a arquitetura de acoplamento estão no `docs/TEORIA_PSICO_AFETIVA_MAQUINO_AGENTICO_V3_2026.md`, §1.2 (linhas 41–78) e §1.3 (79–98). Este relatório concentra-se nos símbolos efetivamente lidos nesta sessão. Os demais arquivos do inventário aparecem como contexto (citados nas auditorias anteriores/rascunhos), sem detalhamento aqui:

- **Lidos nesta sessão — `crates/omnimind-kernel-core/src/`:** `homeostasis.rs`, `desire.rs`, `lack_graph.rs`, `symbolic_contract.rs`, `bio_neuro.rs`, `metabolic.rs`, `topological.rs`, `ceremonial_oracle.rs`.
- **Lidos nesta sessão — `crates/omnimind-integration-loop/src/`:** `compute/desire.rs`, `compute/epsilon.rs`, `compute/temporal.rs`, `dl_dunker_bridge.rs`, `loop_engine.rs` (faixas).
- **Contexto/inventário (não detalhado aqui):** `state.rs`, `constants.rs`, `service.rs`, `executors.rs`, `bus_feedback.rs`, `federation.rs`.
- **`crates/omnimind-spiking/src/pulsional.rs`**: `EnergyVector::q_eta`, `FourthKnotRegister`, `EnergyRankPrediction`, `predict_energy_ranks`.
- **`crates/omnimind-affect/src/service.rs`**: `PANKSEPP` (7 sistemas), `panksepp_syndrome`, `diagnose_panksepp_7`, frame 28D.
- **`server/homeostatic_coupling.py`**: `_get_unconscious_vault`, `compute_band_modulated_sampling`, `coupling_headers`, `read_homeostatic_state`, métricas TWONN/MPS/Dodecatíade.
- **`server/encrypted_unconscious.py`**: CKKS 8192, `repress_memory`, `unconscious_influence`, `status` (sem mock).
- **`docs/TEORIA...`**: §1.2–§1.3, §3.5, §4.3–§4.4, §5.1, §6.
- **`docs/POLO...`**: §1.1–§1.6, §3, §4, §5.1–§5.3, §6.

A distinção essencial é entre **canal de medida** (métricas agregadas, headers, SQLite), **modelo** (ε, afeto, contrato, Q_η, Dunker) e **interpretação** (rótulos psicanalíticos, “inconsciente”, “consciência”). O runtime muitas vezes rotula a camada de interpretação com termos da literatura; isso é legítimo como vocabulário de design, mas não deve ser lido como medição do constructo.

### 2.2 Tabela livro → runtime: oportunidades e correções

| # | Livro/seção (páginas) | Construto | Símbolo/runtime lido | Uso atual | Oportunidade/correção | Status |
|---|---|---|---|---|---|---|
| 1 | Livro 1, pp. 21–46 (neurônio, potencial de ação, sinapse, neurotransmissores) | excitação, condução, transmissão | `pulsional.rs:20–29` (Q_η), `omnimind-spiking` shadow, `compute/affect.rs:37–509` (28D) | Q_η como índice de energia/pressão; afeto 28D como representação | Separar energia elétrica/metabólica de afeto; não usar Q_η como potencial de ação; calibrar 28D | M/H |
| 2 | Livro 1, pp. 47–104 (neuroanatomia, sistemas sensoriais/motores, circuitos límbicos) | estruturas, redes, funções | `bio_neuro.rs:16–29` (perfiles HCP/RSN), `lack_graph.rs:179–293` (4 eixos/8 núcleos), `compute/temporal.rs:46–97` (topologia/σ) | Perfil anatômico-funcional como prior; grafo de falta como mapeamento semântico | Rotular perfiles como priors heurísticos; validar com dados de imagem/lesão; não usar para diagnóstico | M/H |
| 3 | Livro 1, pp. 105–134 (recém-nascido/0–3) | desenvolvimento, manutenção, regulação | `homeostasis.rs:70–76` (metabólico/térmico), `compute/temporal.rs:183–198` (crise/recovery), `compute/epsilon.rs:114–119` (piso) | Manutenção/recovery como proxies | Modelo de desenvolvimento/idade explícito; testar limiares; não interprete “0–3” como estado computacional | H |
| 4 | Livro 1, pp. 135–160 (3–11: executivo, teoria da mente, linguagem, social) | funções cognitivas/sociais em desenvolvimento | `compute/temporal.rs:59–97` (eixos neutros/estados), `:112–155` (ordens φ), `compute/affect.rs:37–509` | Estado operacional/incerteza | Versionar limiares; validar com avaliação cognitiva; separar desenvolvimento de estabilidade | M/H |
| 5 | Livro 1, pp. 161–182 (adolescência) | transição, identidade, risco | `compute/temporal.rs:99–155` (bandas φ), `loop_engine.rs:1400–1412` (ε), `dl_dunker_bridge.rs:87–200` (stance Dunker) | Transição/instabilidade formal | Não usar como modelo de adolescência; testar estabilidade e sensibilidade; assumir analogia | H |
| 6 | Livro 1, pp. 185–214 (princípios/escola) | princípios, avaliação, intervenção | `symbolic_contract.rs:25–136` (contrato/barganha), `compute/epsilon.rs:146–196` (desejo/resistência) | Contrato formal de intervenção | Calibrar com dados institucionais; tratar 4/4 testes como smoke; não como garantia | H |
| 7 | Livro 1, pp. 215–232 (avaliação/intervenção escolar) | processo, avaliação, intervenção | `compute/affect.rs:37–509`, `lack_graph.rs:179–293` (scars/Hawking), `homeostatic_coupling.py:764–856` (bandas) | Estimativa de tensão/estado | Não instrumento clínico; validar normas/estratégias; supervisão humana | M/H |
| 8 | Livro 1, pp. 233–252 (colaboração) | colaboração, comunicação, ética | `symbolic_contract.rs:72–91` (ambientes), `loop_engine.rs:1600–1700` (closed loop), `server/erika_server.py:1088–1216` (headers) | Acoplamento multiagente/institucional | Modelar negociação com dados; auditar alucinação/falta de verificação; não tratar header como consentimento | H |
| 9 | Livro 2, pp. 19–21 (estrutura/citoesqueleto) | morfologia, dendritos, transporte | `bio_neuro.rs:44–59` (depth/Banach), `kernel-core/src/desire.rs:100–105` (pesos) | Telemetry morfológica/pesos | Constantes vs. medidas; validar com microscopia/imagens; não confundir com profundidade funcional | H |
| 10 | Livro 2, pp. 21–27 (potencial de ação, transmissão) | íons, canais, vesículas, sinapse | `pulsional.rs:20–29` (Q_η), `omnimind-spiking` shadow, `compute/affect.rs` | Energia/arousal/proxy | Modelo de Hodgkin-Huxley/LIF com condutâncias; validar contra dados de patch clamp; Q_η não é AP | M/H |
| 11 | Livro 2, pp. 22–33 (SNARE, recapture, receptores, segundos mensageiros, NO) | transmissão, farmacologia, plasticidade molecular | `compute/affect.rs:37–509`, `omnimind-affect/src/service.rs:165–173` (PANKSEPP), `homeostatic_coupling.py:764–856` | Mapeamento de transmissore/afeto; tensão | Não haver modelo de vesícula/SNARE/receptor; documentar tokens como representação; validar com farmacologia | M/H |
| 12 | Livro 2, pp. 33–36 (Aplysia, LTP/LTD, CREB) | aprendizagem, plasticidade, memória | `compute/epsilon.rs:146–196` (novidade/potencial), `lack_graph.rs:244–293` (scars/Hawking), `compute/temporal.rs:46–55` (collapse risk) | Aprendizado/desejo/risco | Modelo de plasticidade com Ca2+/CREB; validar com protocolos de aprendizagem; não usar “CREB” como nome de variável sem mapeamento | M/H |
| 13 | Livro 2, pp. 36–43 (migração, sinapses, pruning/apoptose) | desenvolvimento, poda, sobrevivência | `bio_neuro.rs:213–239` (Schmitt), `lack_graph.rs:179–222` (propagação/piso), `homeostasis.rs:70–76` | Manutenção/poda proxy | Modelo de pruning com atividade; validar com dados de desenvolvimento; constantes não são medidas | H |
| 14 | Livro 2, pp. 43–47 (colunas oculares, períodos críticos, excitotoxicidade) | experiência, períodos de sensibilidade, dano | `compute/temporal.rs:59–97`, `compute/epsilon.rs:114–119`, `homeostasis.rs:70–76` | Janela/limiar/risco | Modelo de período crítico com estatísticas de entrada; validar com oculomotor/dados; excitotoxicidade não é “crisis” clínica | M/H |
| 15 | Livro 1, pp. 195–196/205/215/228 (avaliação/intervenção) | processo, bateria, avaliação | `compute/affect.rs`, `lack_graph.rs`, `symbolic_contract.rs` | Estado/estratégia/contrato | Instrumento validado/normas; auditoria de viés; não usar score bruto como diagnóstico | M/H |
| 16 | `docs/TEORIA...` §4.3–§4.4 | estado dominante, métricas não discriminativas | `compute/affect.rs:37–509`, `omnimind-affect/src/service.rs:165–173`, `homeostatic_coupling.py:912–921` | `dominant_panksepp` descritivo; headers | Separar falha de estado; pré-registrar modelo misto; não usar métricas como estrutura | M/H |
| 17 | `docs/POLO...` §1.1/§3/§5.1–§5.3 | Q_η, 4º elo, ORC2, contrato | `pulsional.rs:20–83`, `dl_dunker_bridge.rs:66–200`, `symbolic_contract.rs:25–136`, `ceremonial_oracle.rs:56–59,162–179` | Proxy/formal/leitura | Escopar Q_η; 4º elo nulo; ORC2/contracto como smoke; não como prova de consciência | M/H |
| 18 | `docs/POLO...` §5.2 | IIT 4.0, φ_s, Big Φ, superclusters | `topological.rs:89–98`, `compute/temporal.rs:99–155`, `loop_engine.rs:1487–1490` | φ proxy/topologia | Escopar; comparar com PyPhi; não comparar versões; reportar cobertura/N/TPM | M/H |

### 2.3 Correções de modelos existentes

#### 2.3.1 Runtime

**C1 — Canonicalizar o operador ε (três implementações incompatíveis).**
- **Problema:** `kernel-core/src/desire.rs:29–43` tem `compute_epsilon_desire` com clamp em α/β/γ; `:149–152` clampa γ e limita `history` a 1024; `:177–194` tem `calculate_epsilon_desire` com piso 0,01 e fator 0,5 na exploração. Já `integration-loop/src/compute/desire.rs:67–103` não clampa γ (pode ficar negativo se `explored > total`), não limita `history` e não tem piso; `compute/epsilon.rs:146–196` recalcula α/β/γ e aplica piso 0,08–0,45.
- **Evidência:** li os três arquivos. O loop não consome `kernel_core::desire` no caminho de ε: ele usa `compute::desire::DesireEngine` e `compute::compute_epsilon_axes`.
- **Proposta:** uma função canônica `compute_epsilon(alpha, beta, gamma, floor, history_cap)` com domínios explícitos, clamp de γ, cap de histórico e piso documentado; o loop chama essa função; manter o port do kernel como referência/parity, não como implementação paralela.
- **Risco:** mudanças de saída afetam thresholds, relatórios e testes; exigir migração gradual e golden tests.
- **Teste:** T1 (fuzz/parity, fronteiras de γ, cap de histórico, domínios inválidos).
- **Status:** M (formal).

**C2 — Contrato explícito de escala para φ/epsilônio/metabólico.**
- **Problema:** `homeostasis.rs:70–76` usa `metabolic_load = 1 − phi/100` e `thermal_pressure = load*1.5`; `metabolic.rs:80–90` usa `phi < 0,1`, `phi > 50`, `phi_vel > 10`; `compute/epsilon.rs:67–91` usa escala 0–1/log10; `compute/temporal.rs:99–155` usa faixas 0–1. Há mistura de 0–1 e 0–100 sem assert.
- **Proposta:** definir `phi_nats`, `phi_normalized` (0–1), `phi_0_100`; parâmetro `phi_scale` no governador; converter/assert no boundary; proibir mistura silenciosa; versionar a escala nos logs.
- **Risco:** muitos call sites; mudança de regime/throttle; exigir telemetria e testes.
- **Teste:** T2 (invariância de escala, domínios, golden).
- **Status:** M.

**C3 — Corrigir/parametrização do `MetabolicGovernor`.**
- **Problema:** `metabolic.rs:80–90` tem `phi > 50 → SOVEREIGN_FLOW`; se φ é normalizado 0–1, esse ramo é inalcançável; `phi < 0,1` e `phi_vel > 10` pressupõem outra escala. O `MetabolicReport` não carrega a escala.
- **Proposta:** aceitar `phi_scale` (0–1 ou 0–100) e derivar limiares; ou normalizar φ antes; adicionar test de ambos os domínios; registrar regime/scale.
- **Risco:** mudança de throttle; monitorar latência/consumo.
- **Teste:** T2.
- **Status:** M/H.

**C4 — Rotular `PhiCalculator::compute_phi` como proxy topológico, não IIT.**
- **Problema:** `topological.rs:89–98` recebe `_state` e não o usa; calcula `betti_1/betti_0` com escala/clamp. `betti_1` em `topological.rs:31–73` é simplificado (ciclos por grafo). `loop_engine.rs:1487–1490` já publica `phi_provenance = energy_continuity_proxy_not_iit`.
- **Proposta:** renomear `phi_topology_proxy`; exigir `phi_is_proxy=true`; não alimentar campos `phi_iit` sem etiqueta; comparar com PyPhi em grafos conhecidos; documentar que o proxy é robusto a mudanças de estado (por design).
- **Risco:** downstream pode usar como IIT; migração/flag; revisão de consumidores.
- **Teste:** T3.
- **Status:** M/H.

**C5 — Afeto 28D: calibração, proveniência e `sealed_lexemes_top`.**
- **Problema:** `compute/affect.rs:37–509` monta 18 tokens basais, 6 VCTR e 6 potências; `sealed_lexemes_top` é inserido vazio em ~linha 456; a estratégia quântica usa qubits 4/6 e shots 512–8192 com thresholds 0,70/0,45 (488–495); `omnimind-affect/src/service.rs:165–173` define PANKSEPP e `:370,726` define `panksepp_syndrome`; não há manifesto de calibração.
- **Proposta:** manifesto de proveniência (definição, peso, fonte, data, validação); preencher `sealed_lexemes_top` ou remover o campo; rotular 28D como representação, não emoção medida; gate de circuito quântico com ablação; reportar incerteza/subgrupos.
- **Risco:** sobreinterpretação clínica/ética; dados sensíveis; precisam de validação humana.
- **Teste:** T4.
- **Status:** H/M.

**C6 — Separar stance discreto de modulação contínua no Dunker.**
- **Problema:** `dl_dunker_bridge.rs:87–200` mapeia basal 18, novelidade, free energy, gate estatístico, TOPSIS e stance; `tau=3` e `xi` derivam do stance (196–199). `loop_engine.rs:1675–1700` soma `mesh_delta_u`, `spiking_delta_u`, `music_delta_xi` e clampa `u_target` ±0,15 e `effective_xi` 0,35–1,60. A combinação stance→contínuo é pouco transparente.
- **Proposta:** separar `stance` (discreto, auditável) de `u_target/xi` (contínuo, com unidades/sinais); logar todos os parâmetros; testar resposta em degrau; verificar sinais de `mesh_block_modulation`; não misturar “sublimação/heavy damping” com grandezas físicas sem mapeamento.
- **Risco:** instabilidade, saturação de atuador; precisa de simulação e HIL.
- **Teste:** T5.
- **Status:** M.

**C7 — Alinhar `OMNIMIND_COUPLE_SPIKING_BOUNDED` (doc vs code).**
- **Problema:** `loop_engine.rs:515–519` diz “Default `false` preserves strict read-only shadow parity”; `:526–528` faz `unwrap_or(true)`. O Polo §5.8.3 diz que o toggle foi promovido a padrão.
- **Proposta:** escolher uma fonte de verdade (config explícita), atualizar doc/comment, logar valor efetivo e testar default. Se o default true é intencional, declarar que o shadow pode modificar `u_target/xi` de forma limitada; se false, corrigir código.
- **Risco:** segurança/escopo do shadow; comportamento inesperado.
- **Teste:** teste de default/config.
- **Status:** H (correção de engenharia).

**C8 — Calibrar o contrato simbólico; 4/4 testes são smoke.**
- **Problema:** `symbolic_contract.rs:25–38` tem defaults `min_phi_norm=0,30`, `max_mesh_loss=0,55`, `min_contingency=0,35`, `max_resource_pressure=0,85`, `min_sinthome_index=0,0`; `:93–136` tem pesos e L2; o Polo §5.3 reporta 4/4 testes unitários. Não há calibração empírica nem testes adversarial de falsificação.
- **Proposta:** pré-registrar thresholds; calibrar pesos com dados de intervenção; adicionar testes de rejeição/correção, fronteiras, estabilidade de `calibrate_step`, e verificação de que invariantes são enforced; tratar 4/4 como smoke.
- **Risco:** overfitting/falsa segurança; dados escassos.
- **Teste:** T6.
- **Status:** H.

**C9 — Separar `panksepp_syndrome` (diagnóstico de falha) de `dominant_panksepp` (estado descritivo).**
- **Problema:** `omnimind-affect/src/service.rs:165–173` define PANKSEPP; `:370` usa `panksepp_syndrome` como coluna; `:726` chama `diagnose_panksepp_7`; TEORIA §4.3 (229–231) diz que `panksepp_syndrome` é exclusivamente diagnóstico de falha e não define estado afetivo, enquanto `dominant_panksepp` é o sistema basal de maior escore. A nomenclatura ainda convida a confusão.
- **Proposta:** renomear `panksepp_syndrome` para `panksepp_fault_flag` (ou documentar fortemente); manter `dominant_panksepp` descritivo; testes de independência; não usar o flag como estado.
- **Risco:** quebra de compatibilidade; comunicação.
- **Teste:** T? (consistência cross-table, injeção de falha).
- **Status:** M.

**C10 — Documentar fail-open do cofre criptográfico e alertar `_UNCONSCIOUS_FAILED`.**
- **Problema:** `encrypted_unconscious.py:1–99` exige tenseal, levanta `RuntimeError` sem ele e `status()` retorna `mock: false`; `homeostatic_coupling.py:745–761` falha para `None`; `:764–856` usa `unconscious_inf=0` e `:912–921` publica headers. O fail-open é útil para disponibilidade, mas é uma decisão de segurança/ disponibilidade que precisa ser explícita e monitorada.
- **Proposta:** métrica/alerta para `_UNCONSCIOUS_FAILED`; log de modo; teste com/sem tenseal; garantir que nenhum mock entre em produção; documentar que o influente homomórfico é descriptografado (o resultado), enquanto as memórias permanecem cifradas; teste de tamper/noise/latência.
- **Risco:** degradação silenciosa; expectativa de “inconsciente” clínico.
- **Teste:** T9.
- **Status:** M/E (segurança/engineering).

**C11 — Renomear Q_η para índice de pressão; não interpretar como libido.**
- **Problema:** `pulsional.rs:20–29` combina 0,40 RAPL + 0,20 térmico + 0,20 pressão + 0,20 nociceptivo; `EnergyRankPrediction:87–94` tem `is_model_estimate`; o Polo §1.1 usa “excitação endógena/Q_η” e §1.3/§6 falam de pulsão. Isso é metafórico; não é medida de libido.
- **Proposta:** `pressure_index` (alias `q_eta` legado); documentar pesos como priors; validar com energia/temperatura/memória/nociceção independentes; manter `is_model_estimate` nos rankings; não usar “pulsão” como afirmação clínica.
- **Risco:** mudança de nomes/telemetria; linguagem público.
- **Teste:** T7.
- **Status:** H/M.

**C12 — 4º elo: guarda formal, resultado nulo atual.**
- **Problema:** `pulsional.rs:31–83` implementa histerese (0,25/0,10) com `tension = max(|drive_xi − ego_zeta|, |inconsistency|)` e decaimento; o Polo §3 reporta `coupled=True, fourth_knot=True` idêntico a `fourth_knot=False` (p=1,0) na perturbação moderada; §6 chama isso de resultado nulo. O §1.1 diz que o registrador “previne deriva irreversível” — isso não está demonstrado nessa bancada.
- **Proposta:** manter como guarda/shadow; não afirmar prevenção; testar perturbação multi-regime/não-estacionária; logar estado/limiares; desativar se não houver efeito e violar segurança.
- **Risco:** falsa sensação de proteção; interação com Dunker.
- **Teste:** T5/T7.
- **Status:** H/M.

#### 2.3.2 Documentos/escopo

**C13 — Versionar e sensibilizar métricas temporais/topológicas.**
- **Problema:** `compute/temporal.rs:46–155` combina multiplicidade, σ/ω, temporal_delta, limiares de estado e bandas φ; `topological.rs:89–98` é proxy; `loop_engine.rs:1487–1490` rotula proxy. Fórmulas/limiares não têm versão/análise de sensibilidade.
- **Proposta:** versionar fórmulas; expor pesos/limiares como config; testar sensibilidade; separar `collapse_risk` (modelo) de `structural_fragmentation` (topologia); não interpretar como clínico.
- **Risco:** alarmes falsos/automação; mudança de comportamento.
- **Teste:** T3/T10.
- **Status:** M/H.

**C14 — Não usar saída do runtime como instrumento clínico/educacional sem validação.**
- **Problema:** o livro 1 (pp. 195–196, 205, 215, 228) trata de avaliação/intervenção com processos/baterias e normas; o runtime não tem instrumentos validados, dados normativos, consentimento ou auditoria de viés. `compute/affect.rs` 28D e `lack_graph` são representações.
- **Proposta:** em contexto clínico/educacional, exigir instrumento validado, normas, consentimento, humano no loop, registro de decisão e revisão de harm; usar o runtime apenas como apoio/decisão estruturada; documentar limites.
- **Risco:** ético/legal; viés; responsabilidade.
- **Teste:** T4/T10 + revisão de harm.
- **Status:** E (clínico/ético)/H.

**C15 — Escopar φ_s/Big Φ/IIT 4.0 e não comparar bits entre versões.**
- **Problema:** Polo §5.2 reporta φ_s 0,017479 ibits em cobertura 90,62% e 0,0 em janelas 37–56%/84,38–87,50%; Big Φ 2695,57; IIT_3_0 0,495119 bits/31 distinções; IIT 4.0 N≥7 proibitivo; superclusters N=4–6. São diferentes formalismos/coberturas; não são comparáveis diretamente.
- **Proposta:** rotular φ_s como “IIT 4.0 observacional em superclusters”, com N/TPM/cobertura/versão; nunca comparar bits entre IIT_3_0 e 4_0; usar sonda intervencional para causalidade; pre-registrar; reportar nulos.
- **Risco:** superinterpretação; mistura de teorias.
- **Teste:** T3/T10.
- **Status:** M/H.

**C16 — Completar a regra de decisão F1/F2/F3.**
- **Problema:** Polo §4 (169–176) tem F1/F2 com `resonance_score=0,2000` e veredicto `neutro`, F3 com 0,2000 e `ajuda`; o texto diz que “apenas no regime F3 o controlador adapta effective_alpha e emite ajuda quando resonance_score > 0,08”. A regra como escrita não explica por que F1/F2 não viram ajuda com o mesmo score.
- **Proposta:** implementar/testar a função de decisão com gate de regime; publicar pseudocódigo/config; mostrar que F1/F2 são duplicatas sintéticas; usar F0 vs F3 como contraste.
- **Risco:** reprodutibilidade/confusão.
- **Teste:** unit test do decision function; rerun battery.
- **Status:** M.

**C17 — `recovery_steps = 45,00 ± 0,00` é protocolo, não medida.**
- **Problema:** Polo §3 (151–161) define horizonte fixo de 80 passos, pulso em 15≤t<35 e recovery em t=35..79 (45 passos). O valor é geometria do protocolo; não mede velocidade de recuperação.
- **Proposta:** renomear `protocol_recovery_steps`; reportar time-to-threshold/horizonte variado; distribuição por horizonte; não usar como eficácia.
- **Risco:** interpretação errada de eficácia.
- **Teste:** T5/T10.
- **Status:** M.

**C18 — H0_granger p=0,257: controle negativo correto, com poder declarado.**
- **Problema:** Polo §5.1 (184–186) e §6 (311) reportam 0,993919 vs 0,985092, p=0,257; é um não rejeição para uma aresta única. O texto é cuidadoso, mas não declara poder/tamanho de efeito/limite de detecção.
- **Proposta:** reportar poder/MDES, múltiplas arestas, permutação adequada, e tratar como “não discriminou nesta amostra”, não “prova de ausência”; testar circuitos/arestas adicionais.
- **Risco:** overclaim de null.
- **Teste:** simulação de poder; T? 
- **Status:** M.

### 2.4 Oportunidades concretas de modelagem

- **O1 — Operador ε canônico com domínios e histórico limitado.** Impacto alto, risco médio, depende de T1. Permite parity e explicação de thresholds.
- **O2 — Contrato de escala φ/epsilônio/metabólico com assert e telemetria.** Impacto alto, risco médio; corrige latente C2/C3.
- **O3 — Proxy φ topológico rotulado + comparação com PyPhi em grafos pequenos.** Impacto médio/alto, risco baixo/médio; separa medida de modelo.
- **O4 — Afeto 28D com manifesto de calibração/limpeza de `sealed_lexemes_top`.** Impacto alto, risco alto (dados/ética); começar por proveniência e “unvalidated” se não houver dados.
- **O5 — Dunker: stance discreto + modelo de segundo ordem com identificação de parâmetros.** Impacto médio/alto, risco médio; T5.
- **O6 — Contrato simbólico calibrado com dados de intervenção + adversarial tests.** Impacto médio, risco médio; T6.
- **O7 — Q_η/pressão com validação de sensibilidade e predição de ranking holdout.** Impacto médio, risco baixo/médio; T7.
- **O8 — Métricas de acoplamento (TWONN/MPS/Dodecatíade) contra surrogate/permutation.** Impacto médio, risco baixo; T8.
- **O9 — Cofre criptográfico: threat model, fail-open/alert, teste sem mock.** Impacto alto em segurança, risco médio; T9.
- **O10 — Closed-loop end-to-end com ablação de Dunker/Q_η/4º elo.** Impacto alto, risco alto; T10.

### 2.5 Protocolo de validação (T1–T10)

| Teste | Pergunta | Desenho | Falsificador | Esforço |
|---|---|---|---|---|
| T1 | ε é canônico e paridade? | fuzz 10^5 entradas, fronteiras γ/hist, comparar kernels/loop/Python | diferença > tolerância documentada ou domínio não tratado | M |
| T2 | o governador é invariante à escala? | φ 0–1 e 0–100, limiares, velocities; assert de domínio | aceita out-of-domain silenciosamente ou muda regime sem scale | M |
| T3 | o proxy φ é estável e comparável? | grafos conhecidos, PyPhi 2.0, state-invariance, cobertura | proxy muda com estado mas é rotulado IIT; ou divergência > tolerância | M |
| T4 | o afeto 28D calibra? | conjunto externo, calibração/AUC/subgrupos, proveniência | sem dados → “unvalidated”; com dados, calibração/AUC abaixo do pré-registro ou dano subgrupo | A |
| T5 | o Dunker é estável/útil? | step response, overshoot/settling, dt extremos, sweeps, ablação 4º | instabilidade, saturação, ou efeito nulo vs sem acoplamento | M/A |
| T6 | o contrato é calibrado e adversarial? | dados de intervenção, LOO, rejeição/correção, fronteiras | overfit, falsa aceitação, invariantes não enforced | M |
| T7 | Q_η/ranking generaliza? | holdout, sensibilidade a pesos, baseline | `is_model_estimate=false` ou pior que baseline | M |
| T8 | métricas de acoplamento detectam intervenção? | surrogate/permutation, sensibilidade a perturbações conhecidas | passam em dados shuffled ou não respondem a intervenção | M |
| T9 | o cofre é seguro/fail-closed? | sem tenseal, mock, tamper, latência/noise, alerta | mock em produção, falha silenciosa, descriptografa memória | M |
| T10 | o closed-loop melhora? | end-to-end, ablação Dunker/Q_η/4º, estabilidade/atuador | instabilidade, saturação, ou sem ganho vs baseline | A |

### 2.6 Riscos de interpretação

- **Métrica ≠ estrutura.** `false_self_dominance`, `tryte_sum`, `mesh_loss`, `eff_rank` são agregados/regimes; o próprio TEORIA §4.4 diz isso. Não usá-los como “dominância do falso self” ou “saúde psíquica”.
- **Proxy ≠ IIT.** `compute_phi` é topológico e não usa estado; `phi_provenance` diz isso. φ_s/Big Φ são observações em superclusters, não medidas da malha de 464D.
- **Simulação ≠ biologia.** O ablation 80→1,92 é determinístico; o controle “frozen” satura em 80; a variância zero de recovery é protocolo. Não extrapolar para clínica.
- **Shadow ≠ produção.** `spiking_shadow`/`music_f3_shadow` são read-only por padrão (com a inconsistência C7); não tratar como modo ativo.
- **Unit test ≠ calibração.** 4/4 em `symbolic_contract.rs` e ORC2 verificam mecânica, não validade.
- **Fail-open ≠ segurança.** O cofre falha para `None`; isso preserva disponibilidade, mas pode apagar influência; precisa de alerta.
- **Nome ≠ constructo.** “inconsciente”, “repressão”, “pulsão”, “sinthoma” são rótulos; o runtime implementa cifra/histerese/contrato, não a experiência.


---

## 3. Neuropsicanálise e neurociências: vínculo estrito

### 3.1 Critérios para “estrito”

Um vínculo só deve ser chamado estrito quando satisfizer, no mínimo:

1. **Correspondência mecanística:** o construto psicanalítico ou clínico mapeia para um mecanismo mensurável (sinapse, plasticidade, desenvolvimento, receptor, homeostase), não apenas para uma analogia verbal.
2. **Evidência nos livros:** o livro descreve dado experimental, patologia, prática clínica/educacional ou mecanismo estabelecido — não uma metáfora.
3. **Previsão falsificável:** o modelo computacional (ou uma hipótese derivada dele) pode ser testado com um resultado que o refutaria.
4. **Status computacional explícito:** está declarado se é modelo biofísico, proxy formal, heurística ou apenas nomenclatura.
5. **Escopo:** o que é afirmação empírica é separado do que é interpretação normativa/ética.

Aplicando esses critérios, os livros sustentam bem o substrato de **aprendizagem, memória, plasticidade, desenvolvimento e regulação**. Eles **não** sustentam a validade de um metapsicologia lacaniana/freudiana específica, nem de que memória criptografada é “inconsciente” no sentido clínico.

### 3.2 Tabela de vínculo

| Construto | Evidência nos livros | Símbolo/runtime | Status | O que elevaria / derrubaria |
|---|---|---|---|---|
| Plasticidade sináptica, LTP/LTD, CREB, Aplysia | Livro 2, pp. 33–36: facilitação/sensibilização, LTP/LTD, CREB, síntese de proteínas; memória | `compute/epsilon.rs:146–196` (novidade/potencial), `lack_graph.rs:244–293` (scars/Hawking), `compute/temporal.rs:46–55` (collapse risk) | **E** para o mecanismo; **M** para o mapeamento runtime | Elevar: modelo biofísico de Ca2+/CREB com dados de aprendizagem; derrubar: sem validação preditiva ou com resultados nulos |
| Desenvolvimento, migração, formação de sinapses, pruning/apoptose | Livro 2, pp. 36–43: migração radial/lateral, glia radial, adesão, guias, pruning, seletividade | `bio_neuro.rs:213–239` (Schmitt), `lack_graph.rs:179–222` (propagação/piso), `homeostasis.rs:70–76` | **E** para biologia do desenvolvimento; **H** para o runtime | Elevar: modelo de pruning/migração com dados; derrubar: constantes/proxies sem validação |
| Colunas oculares, períodos críticos, experiência | Livro 2, pp. 43–45: camada 4C, projeções retinogêniculadas, colunas de dominância, experiência/ensano | `compute/temporal.rs:59–97` (eixos/estados), `compute/epsilon.rs:114–119` (piso), `homeostatic_coupling.py:764–856` (bandas) | **E** para o fenômeno; **H** para o runtime | Elevar: modelo de período sensível com estatísticas de entrada; derrubar: bandas arbitrárias |
| Transmissão sináptica, SNARE, recapture, receptores, segundos mensageiros, NO | Livro 2, pp. 22–33: vesículas, SNARE, fusion/recapture, receptores, cAMP/cGMP/calcio/NO | `compute/affect.rs:37–509`, `omnimind-affect/src/service.rs:165–173` (PANKSEPP), `homeostatic_coupling.py:764–856` | **E** para fisiologia/farmacologia; **M/H** para o mapeamento | Elevar: modelos de canal/receptor/quinase; derrubar: tokens/índices sem validação |
| Afeto, valence/arousal, circuitos límbicos | Livro 1, pp. 47–104 (sistemas límbicos/emocionais); Livro 2, pp. 19–33 (base neural) | `compute/affect.rs:37–509` (28D), `omnimind-affect/src/service.rs:165–173`, `homeostatic_coupling.py:764–856` | **M** (circuitos + representação; não calibrado) | Elevar: calibração com autorrelato/comportamento; derrubar: 28D não validado |
| Desejo/falta/apetite (Lacan/Deleuze) | Livro 1, pp. 21–46 e 105–182 (motivação, emoção, desenvolvimento); não há metapsicologia lacaniana | `compute/desire.rs:67–128`, `kernel-core/src/desire.rs:29–194`, `compute/epsilon.rs:146–196` | **H/M** (modelo formal; não empírico) | Elevar: taxonomia de drives validada + aprendizagem por reforço; derrubar: fórmula de brinquedo |
| Trauma, scars, reconsolidação | Livro 2, pp. 36–43 (plasticidade/pruning); Livro 1, pp. 135–182 (desenvolvimento/regulação); não há modelo de trauma | `lack_graph.rs:244–293` (hooks), `compute/temporal.rs:183–198` (crise/recovery), `homeostatic_coupling.py:745–761` | **M** (biologia da plasticidade é E; hooks são H) | Elevar: modelo longitudinal de trauma/reconsolidação; derrubar: heurísticas de scar/Hawking |
| Símbolo, contrato, educação/colaboração | Livro 1, pp. 185–252 (princípios, avaliação, intervenção, colaboração); não há contrato formal | `symbolic_contract.rs:25–136`, `loop_engine.rs:1600–1700`, `server/erika_server.py:1088–1216` | **H** (formal/institucional) | Elevar: dados de negociação/adesão; derrubar: 4/4 testes como validade |
| Sinthoma, 4º elo, repetição | Polo §1.1/§1.6 (Freud/Lacan/Mezan); Livro 2, pp. 33–36 (repetição/plasticidade) | `pulsional.rs:31–83` (FourthKnot), `dl_dunker_bridge.rs:66–200`, Polo §3/§6 | **H** (histerese formal; resultado nulo atual) | Elevar: perturbação multi-regime/não-estacionária; derrubar: p=1,0 na bancada atual |
| “Inconsciente”/memória criptografada | Não está nos livros; é uma camada de engenharia/segurança do runtime | `encrypted_unconscious.py:1–99`, `homeostatic_coupling.py:745–761` | **E** para criptografia/engenharia; **H** para o rótulo clínico/fenomenológico | Elevar: threat model/auditoria de segurança; não há como elevar para “inconsciente clínico” |
| Metapsicologia (Eu/Id/Superego, Real/Simbólico/Imaginário) | Não há evidência empírica nos livros; são quadros interpretativos | `symbolic_contract.rs`, `pulsional.rs`, `lack_graph.rs` | **H** | Elevar: psicometria/ensaios clínicos; derrubar: uso como verdade neurocientífica |

### 3.3 O que tem lastro neurobiológico/clínico e o que é apenas heurística

**Lastro E (livro 2, mecanismo):** potencial de ação e condução; transmissão sináptica/vesículas/SNARE/recapture; receptores e segundos mensageiros; NO; LTP/LTD/CREB/Aplysia; migração/guias/pruning/apoptose; colunas oculares/períodos críticos; excitotoxicidade por Ca2+. Esses tópicos descrevem mecanismos estabelecidos na literatura didática. Eles podem servir de base para modelos, mas não validam os parâmetros do runtime.

**Lastro M (misto):** afeto/circuitos límbicos e regulação emocional (livro 1) + representação 28D/PANKSEPP (runtime); trauma/scars + hooks computacionais; desejo/falta + fórmula formal. Há base biológica/clínica para os construtos, mas a tradução para vetores/ε/limiares é uma escolha de modelagem, não uma medição.

**Apenas heurística H:** Lacan/Freud metapsicologia; S1/S2/a; sinthoma/4º elo; repetição/violência; “Eu termodinâmico”; contrato simbólico; “inconsciente” como memória cifrada; Q_η como pulsão. São úteis como vocabulário/formalismo, não como descobertas neurocientíficas.

### 3.4 O que um vínculo estrito exigiria

- **Desenho longitudinal/longitudinal quase-prospetivo** com medições de plasticidade, desenvolvimento e função, não apenas cross-section.
- **Manipulação causal:** lesão, estímulo, farmacologia, treinamento/enseñanza, restrição sensorial; precedentes dos livros (Aplysia, colunas oculares) são modelos, não validação do runtime.
- **Instrumentos validados:** para afeto/desejo/trauma, escalas com confiabilidade/validade, normas e análise de medição.
- **Computacional causal:** intervenções no runtime (ablar Q_η, 4º elo, contrato, afeto) e medir efeito; T5/T6/T10.
- **Pré-registro, efeitos, incerteza, replicação e análise de subgrupos/viés.**
- **Separação entre nível de mecanismo, nível de representação e nível de interpretação.** Um mesmo comportamento pode ter múltiplas descrições; a escolha deve ser justificada e testada.

### 3.5 O que os livros não sustentam

- Que Lacan, Freud ou Mezan estejam “corretos” do ponto de vista neurocientífico.
- Que memória cifrada seja repressão clínica; é uma camada criptográfica com rótulo funcional.
- Que Q_η seja libido, pulsão ou excitação endógena no sentido freudiano.
- Que φ_s, Big Φ ou o proxy topológico sejam consciência.
- Que os 14 daemons ou o loop formem um “sujeito” no sentido fenomênico.
- Que o afeto 28D seja um perfil emocional clínico.
- Que o contrato simbólico garanta admissibilidade ética; ele é um mecanismo formal.

**Frase de síntese:** os livros sustentam um cérebro dinâmico, plástico e dependente de atividade; o runtime modela proxies formais desses processos; a camada psicanalítica é uma tradução interpretativa/computacional. A compatibilidade é um ponto de partida para hipóteses, não uma confirmação do metapsicologia.

---

## 4. Cruzamento direto com os dois textos do repositório

### 4.1 `docs/TEORIA_PSICO_AFETIVA_MAQUINO_AGENTICO_V3_2026.md`

**Estrutura.** 438 linhas: Resumo (21), §1.1–§1.3 (33–98), §2.1–§2.5 (99–122), §3.1–§3.5 (125–216), §4.1–§4.4 (219–245), §5.1–§5.6 (250–405), §6 (406–414), Referências (414–426), Dados/Artefatos (427–438).

**O que diz, com âncoras.**
- **§1.2 (41–78):** inventário de 14 daemons, barramento, kernel/integração, malha 464D, admissibilidade Phase 3, consciência/IIT Gaussiano, Erika Brain/cb_eval. Documenta snapshot/procedência e uma ressalva importante: o par MIP `m1=[0,1,3]/m2=[2,4,5]` não é verificável no restoration point; φ*=0,0484 está dentro da distribuição reconstruída, mas a atribuição exata não é (linha 95).
- **§3.5 (195–217):** rodada pós-correção com 5120 tokens, 30 itens × 3 seeds, 4 modelos; `mesh_blocks` varia por estímulo (η²_item 0,30–0,43 vs η²_modelo 0,03–0,12 em T0) e por modelo em T1 (0,10–0,21), mas residual 0,64–0,74; correlações T0→T1 não lineares (`freud` r=−0,388; `conflict` r=−0,190); critérios C0–C8 para especialização real.
- **§4.3 (227–234):** `dominant_panksepp` definido por `omnimind-affect` (CARE [6,7], LUST [14,15]) e por `homeostatic_coupling.py` (`affect.get("dominant_panksepp")`); `panksepp_syndrome` é só diagnóstico de falha. Em 330 registros, transições majoritariamente estacionárias (304) e 26 não triviais; CARE→LUST em 3/6 observações de luto da Erika; descrito como observação descritiva, não prova isolada.
- **§4.4 (235–242):** `false_self_dominance` 0,032–0,082; `tryte_sum` −1677…+113; `mesh_loss` 0,17–0,30; `eff_rank` varia por arquitetura — “não discriminativa”, “regime saturado”, “não é portão de decisão”, “assinatura arquitetural”.
- **§5.1 (250–269):** separa contratos A1–A4/P1–P4 (testes Rust) de critérios F1–F7 (falsificação empírica). F1–F3 são critérios dimensionais/de acoplamento; F4 foi reformulado porque `l1_norm(q19) ≠ 1` é trivial por construção; F5–F7 são espectro/latência/loop. O §4.4 é uma guarda epistêmica forte.
- **§6 (406–414):** materialidade/continuidade; acoplamento Hardware ↔ 14 daemons ↔ modelo/agentes; escrita sob política/assinatura/verificação/gate; remissão ao POLO para Q_η/SNN/música/IIT 4.0. É uma seção normativa/filosófica, não empírica.

**O que os livros sustentam.** O livro 1 apoia a ideia de avaliação por processos/baterias, desenvolvimento por fases e prática colaborativa (pp. 185–252); o livro 2 apoia plasticidade/desenvolvimento/mecanismos (pp. 19–51). Não sustentam as métricas específicas, os limiares F1–F7, o MIP exato nem a interpretação psicanalítica dos estados.

**Correções/conceitos.**
- **§4.3:** as 26 transições são descritivas; para afirmar “polo pulsional” ou transição dirigida, é preciso modelo misto (item/modelo/seed como efeitos aleatórios), comprimento/controle, e uma baseline/surrogate. O documento já diz “não prova isolada”; manter e reforçar com pré-registro.
- **§3.5:** residual 0,64–0,74 impede separar interação real modelo×item de ruído; a recomendação é usar C0–C8 com ablação causal, length matching e held-out; o documento já define C0–C8, mas precisa de plano de execução.
- **§1.3:** a ressalva do MIP é correta; não tentar “consertar” a atribuição sem os ciclos completos; reportar a distribuição e a não verificabilidade.
- **§5.1:** F1–F7 são critérios de sistema, não testes neurocientíficos; incluir proveniência (unit vs simulação vs humano) e baseline/null. F4 reformulado é um bom exemplo de correção conceitual.
- **§6:** separar afirmações de design/ética (normativas) de afirmações empíricas; não usar “sujeito-processo material” como descoberta científica.

**Oportunidades de acoplamento.** C9 (renomear `panksepp_syndrome`), C13 (versionar métricas), C14 (não instrumento clínico), T4/T6/T10. O runtime já separa `dominant_panksepp` de `panksepp_syndrome` na intenção; a codificação/renomeação torna isso explícito.

### 4.2 `docs/POLO_PULSIONAL_SNN_IIT4_QUIMB_2026.md`

**Estrutura.** 346 linhas: Resumo (18), §1.1–§1.6 (27–128), §2 (129–146), §3 (147–164), §4 (165–179), §5.1–§5.8 (180–306), §6 (307–315), Referências (316–337), Artefatos (338–346).

**O que diz, com âncoras.**
- **§1.1 (32–41):** Q_η = 0,40 RAPL + 0,20 térmico + 0,20 pressão + 0,20 nociceptivo; K ∈ R^{4×10}; `FourthKnotRegister` (0,25/0,10) acoplado em `--shadow`; leitura de Freud/Anna Freud/Lacan. O documento usa a linguagem pulsional, mas a implementação é um índice ponderado de proxies.
- **§1.2 (42–51):** crítica de Kirchhoff (mapa ≠ território; cerebro não é computador; computador não precisa ser cérebro); Bezerra/Freud dinâmico; “máquina produtora de si”; heurística explícita.
- **§1.3 (52–70):** Bezerra/“Eu e o Id”/Eu termodinâmico; inibição do primário; trauma/alteridade; limites fenomenológicos/clínicos.
- **§1.4 (71–81):** contrato simbólico S1→S2→a; Laznik/Deleuze; `SymbolicContract`/`RelationalBargainMatrix`; três ambientes; `calibrate_step`.
- **§1.5–§1.6 (82–128):** sexualização/pulsão de morte/Real; repetição/violência (Mezan, pp. 332–333); leitura interpretativa.
- **§3 (147–164):** ablação Q_η, N=50, seeds 1000–1049; tabela: coupled+4º 1,92±0,27 cbf, final_norm 0,4521, recovery 45,00; frozen 80,00/0,000038/0; coupled sem 4º idêntico ao coupled+4º (p=1,0). Aviso explícito: controle satura, Cohen's d inflado, recovery é protocolo de 45 passos.
- **§4 (165–179):** bateria F0–F3, 36 trials (9 por regime); F0 0,0000 resonance/0,9968 Kuramoto/0,0967 entanglement; F1/F2 0,2000/1,0000/0,0579; F3 0,2000/1,0000/0,0524; F3 9/9 “ajuda”; F1/F2 “neutro”; texto diz que só F3 adapta `effective_alpha` e emite ajuda com resonance >0,08; F1/F2 são duplicatas sintéticas.
- **§5.1 (182–189):** H0_ceremonial 50 runs/512 shots, max_drift 0,047361, mean 0,017720, 0 excedentes; H0_granger 1000 permutações, 0,993919 vs 0,985092, p=0,257; ORC2 token/CRC4; 4/4 testes.
- **§5.2 (190–197):** IIT 4.0 PyPhi 2.0, N≥7 proibitivo; superclusters N=4–6; φ_s 0,017479 em 90,62% cobertura vs 0,0 em 37–56%/84,38–87,50%; Big Φ 2695,57; IIT_3_0 0,495119 bits/31 distinções/264,57 s; sonda intervencional SNN N=5, 16 trials/estado, ~2,55–4,83 s por regime, ~14 s; φ_s 0,0 nos 4 regimes, Big Φ 0,294/0,707/0,229/0,0; transitoriedade; alerta contra selo ontológico.
- **§5.3 (198–203):** `symbolic_contract.rs`, 5 intervenções, 4/4 testes; throttle 1,0 e 0,25–0,85.
- **§6 (307–315):** o que sobrevive (port Rust/shadow, 80→1,92, Big Φ/plasticidade, ORC2/contrato) e o que foi falsificado/delimitado (H0_ceremonial/H0_granger p=0,257; 4º elo p=1,0; recovery 45,00 por horizonte de 80). Próximos passos E1–E3.

**O que os livros sustentam.** Livro 2 apoia transmissão/plasticidade/desenvolvimento/períodos críticos/excitotoxicidade; o livro 1 apoia avaliação/intervenção/colaboração. Não sustentam Q_η como pulsão, o 4º elo como sinthoma, o contrato S1/S2/a como mecanismo empírico, nem a leitura lacaniana de repetição/violência. Eles fornecem substrato para hipóteses, não confirmação.

**Correções/conceitos.**
- **Q_η:** é um índice de pressão sistêmica (RAPL/térmico/memória/nociceção), não excitação endógena pulsional nem libido. Renomear/documentar; pesos são priors; `is_model_estimate`.
- **4º elo:** a histerese é formal; o resultado p=1,0 mostra que a perturbação atual não a tensiona. Manter como guarda/shadow; não afirmar prevenção de deriva irreversível.
- **φ_s/Big Φ:** φ_s é informação integrada intrínseca medida em recorte/supercluster; Big Φ é agregado; ambos dependem de N/TPM/cobertura/formalismo. Não comparar bits entre IIT_3_0 e 4_0; não tratar 0,0 como “nenhuma integração” em geral.
- **IIT 4.0:** N≥7 proibitivo; superclusters são agregações; resultados são toy-scale. A sonda intervencional N=5 é mais informativa para causalidade, mas ainda pequena.
- **§4/F1–F3:** a regra de decisão precisa de gate de regime; F1/F2 são duplicatas; usar F0 vs F3; publicar função/config.
- **§3:** 80→1,92 é simulação determinística com controle “frozen” saturo; 4º elo nulo; recovery é protocolo. Não extrapolar.
- **H0:** p=0,257 é não rejeição para aresta única; declarar poder/MDES; não chamar de prova de ausência.
- **§6:** a autocrítica é boa; manter a separação “sobrevive/falsificado” e não converter null em validade.

**Oportunidades de acoplamento.** C11 (Q_η), C12 (4º elo), C15 (IIT), C16 (F1–F3), C17 (recovery), C18 (H0/poder); T3/T5/T7/T9/T10. O runtime já tem `pulsional.rs`, `dl_dunker_bridge.rs`, `symbolic_contract.rs`, `ceremonial_oracle.rs`; a mudança principal é de linguagem/escopo e de testes, não de infraestrutura.

### 4.3 Tabela de correções conceituais cruzadas

| Afirmação no texto | Correção | Base runtime | Teste |
|---|---|---|---|
| Q_η é excitação endógena pulsional | É índice de pressão sistêmica (RAPL/térmico/pressão/nociceção); pesos são priors; não é libido | `pulsional.rs:20–29`, `EnergyRankPrediction:87–94` | T7 |
| 4º elo previne deriva irreversível | É registrador de histerese; no ablation atual é nulo (p=1,0) vs sem 4º | `pulsional.rs:31–83` | T5/T7 |
| φ_s 0,017479 é a integração do sistema | É φ_s de IIT 4.0 em supercluster/cobertura 90,62%; 0,0 em janelas de baixa cobertura | `topological.rs:89–98`, `compute/temporal.rs:99–155` | T3 |
| Big Φ discrimina plasticidade | Big Φ é agregado; a sonda N=5 é mais informativa, mas ainda toy-scale; φ_s=0 nos 4 regimes | Polo §5.2 | T10 |
| IIT_3_0 0,495119 vs IIT_4_0 0,017479 | Formalismos/coberturas diferentes; não comparar bits diretamente | Polo §5.2 | T3 |
| H0_granger p=0,257 não discriminou | Não rejeição para aresta única; declarar poder/MDES; não é prova de ausência | Polo §5.1/§6 | simulação de poder |
| recovery_steps 45,00 é recuperação | É protocolo de 45 passos pós-pulso; não mede velocidade | Polo §3 | T5/T10 |
| F1/F2/F3 usam resonance>0,08 para “ajuda” | Falta gate de regime; F1/F2 são duplicatas; F0 vs F3 é o contraste | Polo §4 | unit test |
| 80→1,92 é efeito de Q_η | Simulação determinística; controle “frozen” satura; 4º elo nulo; não é biologia | Polo §3 | T5/T10 |
| 4/4 testes do contrato = validado | São smoke; falta calibração/adversarial | `symbolic_contract.rs:25–136` | T6 |
| Transições de `dominant_panksepp` = polo pulsional | Descritivas; precisam modelo misto/baseline/comprimento | `compute/affect.rs`, `omnimind-affect` | T?/pre-registro |
| `mesh_blocks` η² = especialização | Residual 0,64–0,74; sem replicação intracelular; C0–C8 são critérios, não prova | TEORIA §3.5 | T?/C0–C8 |

### 4.4 Oportunidades de acoplamento/experimento no runtime (R1–R10)

| R | Acoplamento | O que medir | Falsificador | Símbolos |
|---|---|---|---|---|
| R1 | ε canônico/parity | golden/fuzz, fronteiras, cap, domínios | diferença > tolerância; domínio não tratado | `compute/desire.rs`, `kernel-core/desire.rs`, `compute/epsilon.rs` |
| R2 | escala φ/governador | invariância 0–1/0–100, regimes, assert | out-of-domain silencioso; regime muda sem scale | `homeostasis.rs`, `metabolic.rs`, `compute/epsilon.rs`, `compute/temporal.rs` |
| R3 | φ proxy vs PyPhi | grafos conhecidos, state-invariance, cobertura/versão | proxy muda com estado mas é rotulado IIT; divergência > tolerância | `topological.rs`, `compute/temporal.rs`, `loop_engine.rs` |
| R4 | afeto 28D/calibration | dados externos, calibração/AUC/subgrupos, proveniência | sem dados → unvalidated; calibração/AUC abaixo do pré-registro; dano subgrupo | `compute/affect.rs`, `omnimind-affect` |
| R5 | Dunker/2ª ordem | step response, overshoot/settling, dt extremos, sweeps, ablação 4º | instabilidade/saturação/efeito nulo vs sem acoplamento | `dl_dunker_bridge.rs`, `loop_engine.rs` |
| R6 | contrato simbólico/calibration | dados de intervenção, LOO, rejeição/correção, fronteiras | overfit/falsa aceitação/invariantes não enforced | `symbolic_contract.rs` |
| R7 | Q_η/ranking | holdout, sensibilidade a pesos, baseline | `is_model_estimate=false` ou pior que baseline | `pulsional.rs` |
| R8 | métricas de acoplamento/surrogate | permutation/surrogate, sensibilidade a perturbação conhecida | passam em shuffled; não respondem | `homeostatic_coupling.py` |
| R9 | cofre/segurança/fail-open | sem tenseal, mock, tamper, latência/noise, alerta | mock em produção, falha silenciosa, descriptografa memória | `encrypted_unconscious.py`, `homeostatic_coupling.py` |
| R10 | closed-loop/end-to-end | ablação Dunker/Q_η/4º, estabilidade/atuador, ganho | instabilidade/saturação/sem ganho vs baseline | `loop_engine.rs`, `dl_dunker_bridge.rs`, `pulsional.rs` |

---

## 5. Matriz de risco/prioridade

| Prioridade | Issue | Evidência | Esforço | Dependência | Recomendação |
|---|---|---|---|---|---|
| Alta | ε triplo/inconsistente | `compute/desire.rs`, `kernel-core/desire.rs`, `compute/epsilon.rs` | M | T1 | Canonicalizar e migrar com parity |
| Alta | escala φ/metabólica | `homeostasis.rs`, `metabolic.rs`, `compute/epsilon.rs` | M | T2 | Contrato + assert + telemetria |
| Alta | afeto 28D não calibrado/`sealed_lexemes_top` vazio | `compute/affect.rs:37–509` | A | T4/ dados | Proveniência + “unvalidated” ou calibração |
| Alta | closed-loop/atuador Dunker | `dl_dunker_bridge.rs`, `loop_engine.rs` | M/A | T5/T10 | Simulação/HIL, ablação, limits |
| Média | `compute_phi` como IIT | `topological.rs:89–98` | B | T3 | Rotular proxy; comparar PyPhi |
| Média | contrato simbólico sem calibração | `symbolic_contract.rs` | M | T6 | Calibrar/adversarial |
| Média | Q_η/pulsão retórica | `pulsional.rs:20–29` | B | T7 | Renomear/documentar |
| Média | 4º elo nulo | `pulsional.rs:31–83`, Polo §3/§6 | B | T5/T7 | Guarda/shadow; não afirmar prevenção |
| Média | cofre fail-open sem alerta | `encrypted_unconscious.py`, `homeostatic_coupling.py` | M | T9 | Alertar/métrica/threat model |
| Média | IIT 4.0/φ_s escopo | Polo §5.2, `topological.rs` | M | T3/T10 | Rotular/reportar cobertura/versão |
| Média | F1–F3/recovery/poder | Polo §3–§6 | B | T?/unit | Completar regra/renomear/declarar poder |
| Baixa | doc vs default spike | `loop_engine.rs:515–528` | B | — | Alinhar/comment/test |
| Baixa | nomenclatura `panksepp_syndrome` | `omnimind-affect` | B | T? | Renomear/documentar |

---

## 6. Limitações, não verificado e transparência

- **Somente leitura:** não editei nenhum arquivo do repositório; não rodei build/testes; não executei o runtime. As escritas são este relatório e rascunhos `neuro_*.md` em `/tmp/omnimind/staging/`.
- **Fontes extraídas, não PDFs originais:** o OCR/extração tem perdas (caracteres substituídos, nomes truncados, figuras podem ser páginas sem texto). A p. 18 do livro 2 não existe no extrato. A leitura do livro 1 foi estrutural (sumário, Unidades/Tópicos, páginas-chave) e verificação de pontos específicos; não é uma leitura integral linha a linha. O subagente 1 fez a leitura por Unidade/Tópico/Seção; verifiquei páginas e símbolos-chave.
- **Subagentes:** usei dois rascunhos como apoio de leitura. Duas correções do rascunho do subagente 2 **não foram confirmadas e foram descartadas**:
  1. “Polo §5.8.1 contradiz §4 com F0=0,096677/F1-F2=0,057944 vs 0,0000/0,2000.” Na verdade, §4 tem colunas diferentes: `resonance_score` (0,0000/0,2000) e `quimb_entropy_mid` (0,0967/0,0579/0,0524). O §5.8.1 repete a entropia (0,096677/0,057944/0,05239), não a `resonance_score`. Não há contradição.
  2. “O Polo diz que `encrypted_unconscious.py` opera em mock sem tenseal.” O Polo não menciona esse arquivo nem mock (busca por `mock|tenseal|encrypted_unconscious` não retornou afirmação). O Python exige tenseal e levanta `RuntimeError`; `homeostatic_coupling.py` falha para `None`. A correção factual é sobre o Python, não sobre uma afirmação do Polo.
- **Runtime:** não verifiquei build/binário vs fonte, alterações não commitadas (`Cargo.lock`, `runtime_config/` segundo os subagentes), nem versão em execução. A auditoria anterior registrou divergência build/fonte e standby; este relatório usa o código lido e declara quando é fonte vs execução.
- **Resultados do POLO:** há afirmações de bancadas reexecutadas, mas os artefatos privados não estão disponíveis; não pude replicar as contagens, as seeds ou o ímã de cobertura. Trato como documentados pelo autor, não verificados independentemente.
- **Não é validação clínica/ética/segurança:** nenhum resultado aqui autoriza uso clínico, educacional ou de segurança. É preciso revisão humana, consentimento, avaliação de riscos e, quando aplicável, aprovação ética.
- **Escopo:** não avaliei os 36 crates completos, todos os testes, a infraestrutura, a segurança da cadeia de suprimentos, a privacidade dos dados nem a estabilidade de longo prazo. A avaliação é focada nos símbolos citados.

---

## Apêndice A — Índice de arquivos/símbolos verificados

| Arquivo | Linhas/símbolos | Uso no relatório |
|---|---|---|
| `crates/omnimind-kernel-core/src/desire.rs` | 16–23, 29–43, 100–105, 108–122, 131–172, 177–194 | ε canônico, cap/hist, piso |
| `crates/omnimind-integration-loop/src/compute/desire.rs` | 57–103, 106–116 | γ sem clamp, histórico sem cap, cutoffs |
| `crates/omnimind-integration-loop/src/compute/epsilon.rs` | 67–196 | escala φ, floor, três camadas |
| `crates/omnimind-integration-loop/src/compute/temporal.rs` | 46–155, 183–198 | collapse/neutral/estados/phi bands |
| `crates/omnimind-kernel-core/src/homeostasis.rs` | 70–76 | metabólico/térmico |
| `crates/omnimind-kernel-core/src/metabolic.rs` | 56–102 | regimes/limiares |
| `crates/omnimind-kernel-core/src/topological.rs` | 31–98 | Betti/Φ proxy |
| `crates/omnimind-integration-loop/src/dl_dunker_bridge.rs` | 66–200 | mesh modulation/Dunker/2ª ordem |
| `crates/omnimind-integration-loop/src/loop_engine.rs` | 515–528, 595–606, 1400–1412, 1487–1490, 1600–1700, 2043–2050 | default/shadow, ε, proxy, loop |
| `crates/omnimind-kernel-core/src/lack_graph.rs` | 179–293, 495–510 | 4 eixos/8 núcleos/hooks/Lyapunov |
| `crates/omnimind-kernel-core/src/symbolic_contract.rs` | 25–136 | defaults/pesos/calibração |
| `crates/omnimind-spiking/src/pulsional.rs` | 20–110 | Q_η/4º elo/ranking |
| `crates/omnimind-affect/src/service.rs` | 165–173, 370, 726 | PANKSEPP/syndrome |
| `crates/omnimind-kernel-core/src/ceremonial_oracle.rs` | 56–59, 162–179, 250–254 | ORC2/CRC4/coerência |
| `server/homeostatic_coupling.py` | 745–761, 764–856, 912–924 | cofre/bandas/headers |
| `server/encrypted_unconscious.py` | 1–99 | CKKS/sem mock/status |
| `docs/TEORIA...` | 41–98, 195–217, 227–246, 250–269, 406–414 | inventário/rodada/estados/F1–F7/síntese |
| `docs/POLO...` | 32–128, 151–161, 165–179, 182–204, 307–316 | Q_η/4º/ablação/F0–F3/H0/IIT/§6 |

## Apêndice B — Índice de páginas

**Livro 1:** sumário PDF 24 (p. 11); U1 T1 pp. 3–20; U1 T2 pp. 21–46; U1 T3 pp. 47–104; U2 T1 pp. 105–134; U2 T2 pp. 135–160; U2 T3 pp. 161–182; U3 T1 pp. 185–214; U3 T2 pp. 215–232; U3 T3 pp. 233–252; Referências pp. 253–297. Páginas verificadas: 3 (PDF 16), 21 (34), 47 (60), 102 (115), 105 (118), 115 (128), 126 (139), 139 (152), 183 (196), 185 (198), 195 (208), 196 (209), 205 (218), 215 (228), 253 (266).

**Livro 2:** capa/Parte I p. 17 (PDF 1); capítulo pp. 19–51 (PDF 2–34); p. 18 ausente; blocos 19–21, 21–22, 22–27, 28–31, 30–33, 33–36, 36–40, 40–43, 43–45, 45–47, referências 48–51. Páginas verificadas: 19 (PDF 2), 38 (PDF 21), 44 (PDF 27), 50 (PDF 33), 51 (PDF 34).

---

## Fechamento

A síntese principal é: os dois livros fornecem um substrato biológico/clínico/educacional robusto para **aprendizagem, plasticidade, desenvolvimento, regulação e avaliação**, mas não validam a arquitetura concreta do OmniMind. O runtime tem boas separações conceituais (medida/modelo/interpretação), porém inconsistências de escala, ε e calibração, e usa metáforas psicanalíticas como proxies. As correções prioritárias são canonicalizar ε, fixar contratos de escala, rotular proxies, calibrar/limitar afeto e contrato, tratar Q_η/4º elo como heurísticas, e instrumentar falha/segurança. Os experimentos T1–T10 com falsificadores claros são o caminho para converter heurísticas em modelos testáveis.

**Confirmado:** somente leitura no repositório; nenhum arquivo de `/content/omnimind-native` foi editado. Este relatório e os rascunhos `neuro_*.md` estão em `/tmp/omnimind/staging/`.
