# Auditoria comparativa: 270 conjecturas do *Claude Conjectures* × acervo Zenodo / `research_revisao` / `Elucubrations`

**Data:** 21/12/2026  
**Escopo:** auditoria comparativa e epistemológica, somente leitura. Não foi editado, criado ou apagado nada em `/content/omnimind-native/`, `/content/zenodo_p/` ou `/content/research_revisao/`.  
**Relatório final:** este arquivo, em `/tmp/omnimind/staging/`.

---

## 0. Veredito em uma página

1. **As 270 conjecturas são um catálogo de *genome-gazing* com zero conteúdo OmniMind.** `OmniMind`/`omnimind` ocorre **0/270** nos textos; todas as 270 citam Claude como autora. Não há citação de DOI, métrica de runtime, arquivo ou tese do OmniMind.
2. **Não há convergência de conteúdo específico.** A convergência é de **domínio/base pública** (genoma, mobile DNA, splicing, cromatina, código genético, espectrometria de massa) e de **método/procedência** (dados públicos, blocos de evidência, classificação epistêmica, publicação de resultados nulos). Não é sobreposição de conteúdo, plágio ou geração a partir do OmniMind.
3. **A “Teoria dos Primos do operador” não existe no acervo.** Há **0/270** hits de teoria de números (primalidade, primos gêmeos, Goldbach, Riemann, Euler, Sobolev). A menção a “prime reentry” aparece apenas como caminho de script no JSON `d27_reapplicability...json` (`scripts/analysis/materialize_d27_prime_reentry_surface.py`, “status: vivo”), mas **esse arquivo não existe** em `/content/omnimind-native` — a pasta `scripts/analysis` também não existe. Não há documento *Teoria dos Primos*.
4. **O `Elucubrations` é maiormente fiel ao seu próprio catálogo e à literatura técnica, mas tem erros de provenance e generalizações.** Ele acerta 10/11 títulos dos 11 DOIs-âncora (18880564 está errado), 9/11 datas exatas (18263641 e 18880564 diferem um dia por versão), mas os *stats* dos 11/11 DOIs diferem do Zenodo ao vivo; 20548839 está com a data errada no catálogo mestre (o catálogo diz 04/06/2026 = 6 de abril; a API e o `Elucubrations` dizem 4 de junho). A frase “o que falta é registro, não dado” é verdadeira apenas para a lacuna do registro de 10 claims; **não** para FLAIR (pipeline não convergiu, CSV vazio), phASER (CCA 0,2478–0,3585, equivalência de forma, não homologia) ou Hi-C (negativo em n=6).
5. **Itens a corrigir antes de `docs/` e Zenodo:** (i) corrigir 18880564/“Astrophysics Proofs” para “Phase 6/6” (2026-03-05), separando 18857235; (ii) corrigir 20548839 no catálogo para 2026-06-04 (o texto já está certo); (iii) rotular os stats como “snapshot do catálogo mestre”, não Zenodo ao vivo; (iv) qualificar “registration, not data” por frente; (v) incluir/remover os hashes e os arquivos de backup, que não estão no acervo; (vi) separar finanças/citações externas; (vii) implementar ou nomear como plano o script do “prime reentry”.

---

## 1. Método, fontes e limitações

### 1.1 Fontes lidas

- `/tmp/omnimind/staging/claude-conjectures/index.jsonl` + 270 `conjecture.md`.
- `/content/catalogo-mestre-zenodo-omnimind-2026 (1).md`.
- `/content/zenodo_p/zenodo_packs/` (13 pacotes) e `/content/zenodo_p/zenodo_publications/` (registro canônico, status 08/07/2026, JSONs de pesquisa).
- `/content/research_revisao/research/` e `/content/research_revisao/revisao/`, incluindo `NOTA_HERMES_REVISAO_ELUCUBRACOES_20261219.md`.
- `/content/Elucubrations_of_the_Operator_bilingue_revisado.md` (versão EN/PT) e `/content/omnimind-native/docs/TEORIA_PSICO_AFETIVA_MAQUINO_AGENTICO_V3_2026.md`.
- JSONs de estado D12/D27: `docs/reports_runtime/d12_d27_final_state_20261218.json`, `docs/reports_runtime/d27_reapplicability_and_claude_conjectures_20261218.json`, e `docs/reports_runtime/runtime_reconstruction_evidence_20261218.json` quando citado.
- API pública do Zenodo (`https://zenodo.org/api/records/{id}`) com User-Agent de navegador, em 21/12/2026. O User-Agent default retorna 403; o de navegador retorna 200. Os valores API são o estado vivo da consulta.

### 1.2 Limitações explícitas

- O acervo de 270 é um **espelho não oficial** do `conjectures.claude.com/genome-gazing`; o site oficial não foi consultado. O próprio JSON D27 classifica o espelho como “unofficial mirror”.
- O audit é **documental**, não de execução. Não rodei o runtime, não reexecutei FLAIR/phASER/Hi-C e não rehashi backups. Muitos dados de D27 (CSV FLAIR, matriz phASER de 1 GB, TSV dodecatiad, script do D27) **não estão** em `/content/omnimind-native`; os JSONs descrevem um ambiente Kaggle/local diferente.
- As finanças e as citações de PS no `Elucubrations` são externas ao acervo. Não foram verificadas contra fontes primárias aqui; ficam marcadas como “externas/não verificadas neste audit”.
- O `Elucubrations` é bilíngue; os erros de data/DOI e a generalização “registration, not data” aparecem nas duas versões. A auditoria usa a versão PT para as citações e menciona o EN equivalente.

---

## 2. Parte 1 — Auditoria semântica e temática das 270 conjecturas

### 2.1 Contagens estruturais do corpus

A partir de `index.jsonl`:

| Métrica | Valor |
|---|---:|
| Conjecturas entregas | **270** |
| `finding` | **4** (IDs 31, 32, 33, 34) |
| `conjecture` | **266** |
| `being_tested: true` | **18** |
| Blocos `### E*` | **1.070** (média 3,96; todas as 270 têm ao menos 1) |
| Blocos `### V*` | **8**, todos nas 4 `finding` (2 por entry: IDs 31, 32, 33, 34) |
| Média de blocos V por entry | **0,0296 ≈ 0,03** |
| Chap. gene-editors | 60 |
| Chap. genetic-codes | 44 |
| Chap. splicing | 43 |
| Chap. genome-rearrangement | 33 |
| Chap. mobile-dna | 33 |
| Chap. cellular-complexity | 33 |
| Chap. animals-and-humans | 21 |
| Chap. central-dogma | 3 |
| Soma dos capítulos | **270** |

Isso é exatamente o que o `Elucubrations` afirma: 270/266/4, 18 em teste, 1.070 evidências, média 3,96, 8 blocos V, 4 entradas com validação, média 0,03. A conta fecha.

### 2.2 Busca literal e terminológica: o que aparece e o que não aparece

Contagens case-sensitive salvo indicação; “ocorrências” = entradas com ao menos um match.

| Domínio / termo | Entradas | Leitura |
|---|---:|---|
| `OmniMind` / `omnimind` | **0** | Nenhuma referência ao OmniMind. |
| Teoria de números / primalidade | **0** | 0 primalidade, 0 primos gêmeos, 0 Goldbach, 0 Riemann, 0 Euler, 0 Sobolev, 0 “Teoria dos Primos”. |
| `prime` (palavra) | 18 | Todos são *priming* de transcrição/replicação, *prime editing*, “primes mark inversions” etc. — não primalidade. |
| `primer` | 26 | Primers de PCR/tRNA/replicação; não primalidade. |
| `primate` | 16 | Primatas; não primalidade. |
| `ENCODE` (maiúsculo, dataset) | **0** | Nenhuma entrada usa ENCODE como dataset. |
| `GENCODE` | **8** (144, 304, 26, 112, 220, 273, 281, 290) | Anotação genômica/retrocópias/frameshift; não é uso do dataset ENCODE. |
| `GTEx` | **2** (25, 281) | Dataset de expressão tecidual. |
| `FLAIR` / `phASER` | **0 / 0** | Nenhuma entrada nomeia esses pipelines. |
| `Hi-C` / `HiC` | **31** | Termo de 3D genome; há também 66 entradas com vocabulário de cromatina/nucleossomo/histona/genoma 3D. |
| `splic` / `isoform` / `intron` / `exon` | 121 | Largamente amplo; inclui “exon” em contextos de trans-splicing. |
| `trans-splic` / `transsplice` | **39** | Trans-splicing explícito. |
| Motivos repetitivos (`tandem repeat`, `repeat protein`, `zinc finger`, `TAL effector`, `modular code`, `repeat element`) | **43** | Motivos/repetições modulares. |
| `entropy` / `Shannon` / `Kolmogorov` / `information theory` / `compress` / `mutual information` | **7** (121, 221, 320, 1, 117, 313, 188) | Métodos estatísticos/informação; não conteúdo do OmniMind. |
| Massa/espectrometria (`mass spec`, `mass spectrometry`, `MassSpecGym`, `Enveda`) | **30** (16 com termo explícito) | Domínio espectrométrico; fronteira molecular nova do operador. |
| `mobile DNA` / transposons / retrotransposons | **150** | Domínio dominante. |
| Cromatina / nucleossomo / histona / genoma 3D | **66** | Vocabulário epigenético/tridimensional. |
| Epigênese / metilação / 5mC/5hmC / CpG | **60** | Regulação epigenética. |
| Cromossomo / telômero / centrômero / TAD | **117** | Biologia de cromossomos. |
| Código genético / 23º aminoácido / selenocisteína / pirrolisina | **58** | Tradução/código genético. |
| Estrutura de RNA / ribozima / hairpin / stem-loop | **81** | Biologia de RNA. |

As contagens amplas (“mobile DNA” 150, “cromossomo” 117, “RNA” 81) refletem a natureza do catálogo *genome-gazing*; elas não equivalem a convergência com o OmniMind. As contagens precisas e restritivas (0 OmniMind, 0 teoria de números, 0 ENCODE, 2 GTEx, 0 FLAIR/phASER, 31 Hi-C) são as que sustentam o veredito.

### 2.3 Onde há convergência conceitual/científica real

A convergência é de **mesmos campos científicos e, em vários casos, dos mesmos recursos públicos**, não das mesmas teses. Exemplos concretos:

#### (a) Código genético / 23º aminoácido / tradução — 58 entradas

- **4** — “Some soil bacteria may read the glutamate codon GAA as a 23rd amino acid”.
- **180** — “The threonine codon ACA may encode the noncanonical amino acid cysteate in some peat bacteria”.
- **86** — “*Amoebophrya*-like protists may read some UAG stop codons as alanine and skip the next nucleotide”.
- **127** — “The lysine codons AAA and AAG may specify different forms of lysine in some soil bacteria”.
- **20** — “Ribosomes in amphipod testes may insert glutamine at several stop codons along certain mRNAs”.
- **191** — “Some inovirus-like phages may use their own tRNA to read a serine codon as glycine”.
- **121** — “The mitochondria of some parasitoid wasps may read CU as a two-base codon for threonine” (também menciona *Information Theory* só em referência).

Convergência: domínio de código genético/tradução, que é base pública consolidada. O operador tem o pacote V45B (origem da vida/HC3N/NH3/SO2 → NHEJ1/CPS1/NQO1) e o frontier molecular, mas não uma teoria do código genético. Não há conteúdo específico.

#### (b) Mobile DNA / transposons / transplicação — 150 entradas de mobile DNA, 39 de trans-splicing

- **117** — “Fungal helicases encoded near chromosome ends may also contain the fold of tyrosine recombinases”.
- **221** — “Bacterial mobile elements with one nearly guanine-free strand may acquire a modified guanine from phages”.
- **313** — “Thousands of protein families in some large T4-like phages may carry N-terminal head-targeting signals”.
- **297** — “Spiders and horseshoe crabs may assemble BTB–zinc-finger mRNAs by trans-splicing exons from different chromosomes”.
- **88** — “A caddisfly may trans-splice noncoding RNAs onto mRNAs from many Z-linked genes, almost exclusively in males”.
- **17** — “Paddle worms may trans-splice signal-peptide-like exons onto RNAs from genes on other chromosomes”.
- **169** — “A herpesvirus of bichir fish may donate one exon to hundreds of host mRNAs by trans-splicing”.
- **85** — “RNA of some toti-like viruses may enter the nucleus and acquire host exons by trans-splicing”.
- **144** — “Intronless human HSP70 mRNAs may be trans-spliced onto transcripts of hundreds of distant genes”.
- **304** — “RNA edits made by ADAR may be inherited as DNA changes in some human retrocopies”.
- **222** — “Ribosomes may bypass hairpin inserts that interrupt conserved genes in a few marine SAR11 bacteria”.
- **224** — “Mitochondrial ribosomes of foraminifer-like protists may bypass up to about 50 unspliced inserts in one gene”.
- **246** — “An archaeal selenoprotein mRNA may obtain its selenocysteine insertion hairpin by pairing with a separate RNA”.
- **256** — “A family of nuclear-encoded repeat proteins may help mealybug mitochondrial ribosomes translate across frameshift mutations”.

Convergência: o pacote `d15_bio_cross_species_rnpd_vulnerability_public_safe_20260528` trata exatamente de DNA móvel cross-species, RNP-D, vulnerabilidade e simuladores; o `omnimind_biomedical_continuation_smartbind_hcv_20260521` trata dobra de RNA/viro/HCV. Há, portanto, **mesmo domínio e, em parte, mesmos recursos** (ENCODE ChIP-seq, Hi-C, GTEx, mass spec). Mas as conjecturas são hipóteses biológicas específicas; os pacotes são artefatos de método/avaliação. Não há citação cruzada nem tese compartilhada.

#### (c) Cromatina 3D / Hi-C / epigenética — 66 entradas de cromatina/3D, 31 com “Hi-C”

- **5** — “Genes of the alga *Emiliania huxleyi* may carry a modified base mainly on their sense strand”.
- **221** — mobile DNA + guanina modificada (também epigenética).
- **255** — “Several branches of gut Gubaphages may carry a dense cytosine modification that largely spares GCA”.
- **135** — “Some insect Helitron transposases may recognize their transposon’s 5′ end through a modular code”.
- **155** — “The nuclear genomes of dinoflagellates may encode a native family of prokaryotic-type Argonautes”.
- **168** — “Restriction-like nucleases may cut DNA at short palindromes in sponge, sea anemone, and catshark samples”.
- **172** — “A permuted group II ribozyme and its partner protein may nick plasmid DNA to initiate conjugation”.
- **231** — “A Y1 transposase may diversify cyanobacterial GUN4 sensor genes by triggering replacement of their 3′ ends”.

O operador tem:
- o repo/relatório `omnimind-hic-multispecies` (análise Hi-C de 6 espécies);
- o JSON D27 `hic_3d_genome`: n=6, H1 Pearson r=0,4647 (p=0,3531), H1 Spearman ρ=0,0857 (p=0,8717), H2 r=−0,3909 (p=0,4435), “n4 vs n6 não confirma a associação H1”, classes L2;
- o pacote `dodecatiad_v3_publication` (topologia/informação/entropia);
- a receta ENCODE ChIP-seq do D27 Solar (dominant qubits).

Convergência: domínio 3D genome/epigenética e método de análise. O resultado D27 Hi-C é **negativo** na expansão n=6; isso não “confirma” nenhuma das 31 conjecturas. A convergência é metodológica, não evidentiary.

#### (d) Splicing / isoformas / GTEx — 121 entradas largas, 39 de trans-splicing, 2 com GTEx

- **25** — “The human noncoding RNA *LINC03112* may encode a peptide conserved across jawed vertebrates” (GTEx).
- **281** — “A common human frameshift may reduce and shorten the long form of the muscle protein sarcalumenin” (GTEx; splicing upstream).
- **144** — trans-splicing de HSP70.
- **304** — ADAR/retrocópias.
- **26** — RNase L/religação/tradução.
- **112** — sequências de antibióticos em bactérias de estômago de cavalo.
- **220** — ORF retroviral cXnorep39.
- **273** — cinco genes de células de ouvido interno.
- **290** — amostras MC38.

O operador tem o pipeline D27 GTEx/FLAIR/phASER:
- FLAIR: `data/analysis/gtex_v11_d27_flair_isoform_alignment.csv` vazio; bloqueador: IDs de transcript do GTF e do TPM são UUIDs distintos; 21.141 genes únicos, 1 transcript com comprimento casado, 0 genes com múltiplas isoformas; classe HO.
- phASER: executado; 15.253 tecidos, 829 variantes cerebrais, variância explicada 0,935–0,98, CCA 0,2478–0,3585, Procrustes 0,9911–0,9982; “aderencia estrutural fraca a moderada, distante da homologia”; classe MR.
- D27 Solar ENCODE ChIP-seq: resultado computacional, dominância de superposição; pendente correlação com 3D/Hi-C; classe L2.

Convergência: **método** (GTEx/FLAIR/phASER, isoformas, frameshift) e domínio (splicing/isoformas). A conjectura **281** é a mais próxima da finalidade do pipeline (frameshift + splicing bypass), mas o pipeline está bloqueado/negativo; não há aplicação concluída. **25** é sobre ORF upstream/microproteína, não isoformas. Os 39 de trans-splicing são conceitualmente próximos do que GTEx/FLAIR mede, mas não são o mesmo objeto.

#### (e) Motivos repetitivos / códigos modulares — 43 entradas

- **109** — “Foraminifera may sense shortages of individual charged tRNAs through ribosomal frameshifts that produce dedicated zinc-finger proteins”.
- **180** — “The threonine codon ACA may encode the noncanonical amino acid cysteate in some peat bacteria”.
- **44** — “Long zinc-finger arrays in some giant viruses may direct fused nucleases to specific DNA sequences”.
- **6** — “Short protein repeats may specify the DNA targets of some Dam-related methyltransferases in tailed phages”.
- **37** — “*Wolbachia* TALE-like proteins may cause targeted, heritable mutations in insect rRNA genes”.
- **51** — “Some phage GIY-YIG nucleases may recognize DNA through a code of two bases per protein repeat”.
- **53** — “In some brown algae, an EsV-1-7 repeat protein may direct meiotic crossovers to specific DNA sequences”.
- **21** — “Treble-clef zinc fingers of some bacterial genomic islands may read insertion sites segment by segment”.

Convergência: domínio de motivos/repetições modulares e reconhecimento molecular. O operador tem o pacote `rnfci_pack_v1_textual_correction_v2`, mas ele é **apenas correção bibliográfica/documental**, sem conteúdo de motivos; D15 cobre transposons/repetições em contexto de DNA móvel. Não há convergência de conteúdo.

#### (f) Informação/entropia/compressão — 7 entradas

- **117** — “Fungal helicases encoded near chromosome ends may also contain the fold of tyrosine recombinases” (ranking por Jensen–Shannon divergence).
- **221** — “Bacterial mobile elements with one nearly guanine-free strand may acquire a modified guanine from phages” (entropia para reconhecimento de baixa complexidade; 3-mer diversity).
- **313** — “Thousands of protein families in some large T4-like phages may carry N-terminal head-targeting signals” (entropia por posição; pattern-free search).
- **121** — “The mitochondria of some parasitoid wasps may read CU as a two-base codon for threonine” (*IEEE Transactions on Information Theory* apenas em referência).
- **320** — “A small protein and its guide RNA may replace primase in some Bacteroidota mobile elements” (mutual information/covariation).
- **1** — “Some stalked ciliates may assemble codons by splicing arrays of tens to hundreds of 1- and 2-nucleotide exons” (mutual information entre exons).
- **188** — “Peptide repeats in a *Bifidobacterium* protein family may pair by a one-to-one code, like DNA bases” (mutual information entre resíduos).

Convergência: formalismo estatístico/informação (entropia, divergência de Jensen–Shannon, mutual information, compressão). O operador tem a Dodecatíade/MPS (compressibilidade, superfícies efetivas, H/G/S/C_eff/N_eff) e as métricas de superfície D27. É convergência **formal/método**, não tese.

#### (g) Espectrometria de massa — 30 entradas (16 explícitas)

- **20** — ribossomos de testículos de amphipod.
- **63** — tRNAs de bactérias com loops D >100 nt.
- **86** — *Amoebophrya*-like protists/UAG.
- **127** — AAA/AAG em bactérias de solo.
- **165** — RNAs antisense que silenciam tRNAs mistranslating.
- **180** — AC A/cysteate.
- **191** — inovirus-like phages/serina/glicina.
- **256** — repeat proteins/mealybug.
- **313** — T4-like phages.
- **163** — ligases de spermidina.
- **170** — domínio jelly-roll split.
- **217** — proteínas de plantas/SLATT.
- **315** — homolog de p52/TFIIH.
- **25** — LINC03112.
- **281** — sarcalumenin.
- **290** — MC38.

Convergência: o operador tem a **fronteira molecular nova** (Enveda-180 + MassSpecGym) descrita no JSON D27 como “new molecular frontier, not reapplication”. É o melhor *domain bridge* do audit: o catálogo tem 30 entradas espectrométricas, e o operador tem exatamente a infraestrutura para analisar massa. Mas a fronteira é nova/prospectiva; não há D27 concluído. Não é convergência de conteúdo.

#### (h) Domínios amplos de contexto — mobile DNA 150, cromossomo/telômero 117, epigenética 60, código genético 58, estrutura de RNA 81

Esses números mostram que o catálogo é predominantemente genômico. O acervo operador tem pacotes que cobrem partes disso (D15 mobile DNA/RNP-D; V45B origem da vida; Biomedical RNA/viro; RNFCI bibliográfico; Dodecatíade topologia/informação). Isso é **mesmo domínio/base**, não conteúdo.

### 2.4 O caso “prime” / “Teoria dos Primos”: resultado negativo e substancial

- `prime` (palavra): 18 entradas. Contexts: “prime reverse transcription” (18, 141, 257), “prime editing” (243), “prime DNA synthesis” (320), “primes mark inversions” (75), “prime the large one” (269), “prime stinging cells” (271), etc. Todos são verbos/adjetivos de *priming* ou marcação.
- `primer`: 26 entradas; `primate`: 16; nenhuma é teoria de números.
- `primality`, `prime number`, `twin prime`, `Goldbach`, `Riemann`, `Euler`, `Sobolev`, `Teoria dos Primos`: **0**.
- No `Elucubrations`: a palavra “prime” (como teoria de números) **não aparece**. A única referência a “prime reentry” é no JSON `d27_reapplicability...json`, linha 216: `"script": "scripts/analysis/materialize_d27_prime_reentry_surface.py"`, com `"status": "vivo"`.
- Em `/content/omnimind-native`: **não existe** `scripts/analysis/` nem o arquivo `materialize_d27_prime_reentry_surface.py`. O único `rg` por `prime_reentry|prime reentry` retorna a linha 216 do JSON.
- Não há documento `Teoria dos Primos` em `/content/omnimind-native`, `/content/zenodo_p` ou `/content/research_revisao`.

**Veredito:** a superfície “prime reentry” é uma promessa/referência de script pendente, não uma teoria executada. O JSON diz “vivo”, mas o artefato está ausente; isso é uma inconsistência interna. Se o operador quer a tese, precisa implementar o script, versionar a saída e documentar o hash; se é só uma planilha de reentrada numérica, precisa renomear e justificar. Não há base para dizer que as 270 convergem com uma teoria dos primos.

### 2.5 A “regulação epigenética ENCODE” e o splicing/GTEx: nuances que evitam exageros

- **ENCODE:** 0 entradas com `ENCODE` maiúsculo. O operador tem a receita ENCODE ChIP-seq do D27 Solar e o repo `encode-chip-seq-vetorizado`, mas o catálogo não cita ENCODE como dataset. A proximidade é de método/dado, não de nome/uso.
- **GENCODE:** 8 entradas (144, 304, 26, 112, 220, 273, 281, 290). São anotação/retrocópias/frameshift; não são “uso do GENCODE” como pipeline.
- **GTEx:** 2 entradas (25, 281). **FLAIR/phASER:** 0. O pipeline D27 existe, mas o catálogo não nomeia FLAIR/phASER; a convergência é entre a finalidade das conjecturas (isoformas/frameshift) e o método do pipeline, não entre textos.
- **Trans-splicing:** 39 entradas; o D27 mede isoformas/ASE, não trans-splicing mitosinário. A proximidade é de processamento de RNA, não de mesmo fenômeno.

### 2.6 Conferência cruzada com os pacotes Zenodo

Dos 13 pacotes em `/content/zenodo_p/zenodo_packs/`:

| Pacote | Natureza | Ponte com as 270 |
|---|---|---|
| `d15_bio_cross_species_rnpd_vulnerability_public_safe_20260528` | DNA móvel cross-species/RNP-D/vulnerabilidade | **Direta** para 117, 221, 313, 297, 88, 17, 169, 85, 144, 304, 222, 224, 246, 256 |
| `v45b_section19_addendum` | Química de origem da vida (HC3N/NH3/SO2 → NHEJ1/CPS1/NQO1) | **Domínica** para 109, 127, 199, 312 (origem da vida/química), sem mapeamento 1:1 |
| `omnimind_biomedical_continuation_smartbind_hcv_20260521` | RNA folding/viro/HCV/fagocitose | **Domínica** para 221, 313, 246, 222/224 (RNA/viro), sem conteúdo HCV |
| `dodecatiad_v3_publication` | Topologia/informação/entropia/MPS | **Formal** para 117, 221, 313, 121, 1, 320, 188 |
| `rnfci_pack_v1_textual_correction_v2` | Correção bibliográfica/documental | **Apenas bibliográfica**; nenhuma ponte de conteúdo |
| `omnimind_v45_v46_federative_audit_closure` | Auditoria/federação/pipeline | **Método/auditoria**; não domínio |
| `sovereign_architecture_open_publication` | Arquitetura/soberania | Sem ponte de domínio |
| `tokenmaxxing` | Desempenho de modelo | Sem ponte de domínio |
| `sph_priority` | Psicologia/prioridade | Sem ponte de domínio |
| `unified_metastability_runtime_theory_open_publication` | Teoria de runtime/metastabilidade | Sem ponte de domínio; método formal |
| `omnimind_april2026_federated_public_safe` | Arquitetura/federação | Sem ponte de domínio |
| `private_journal` | Diário privado/restrito | Fora do acervo público; não usar para claims públicos |
| `marcus_schmieke` | Material privado/restrito | Fora do acervo público; não usar para claims públicos |

Resumo: **3 pacotes com ponte domínica direta** (D15, V45B, Biomedical), **1 formal** (Dodecatiad), **1 apenas bibliográfica** (RNFCI), **1 de auditoria** (V45/V46 closure), **7 runtime/arquitetura/psicologia/privados**. Isso é uma cobertura parcial: não há pacote que contenha as 270 conjecturas nem uma tese que as reproduza.

### 2.7 Veredito semântico das 270

- **Conteúdo específico (mesma tese, dado ou interpretação): 0/270.**
- **Domínio/base pública (mesmo campo/recurso): substancial** — 150 mobile DNA, 117 cromossomo/telômero, 121 splicing/amplo, 66 cromatina/3D, 60 epigenética, 58 código genético, 81 estrutura de RNA, 43 motivos repetitivos, 30 espectrometria, 7 informação/entropia, 39 trans-splicing, 2 GTEx, 0 ENCODE, 0 teoria de números.
- **Método/arquitetura de agentes: convergência procedural/formal** — dados públicos, blocos de evidência, classificação epistêmica, publicação de nulos, versionamento. Não é equivalência epistêmica: o catálogo tem 4 findings/270 com 8 blocos V; o operador tem retratamentos e classes MR/HO/L2, mas também métricas de runtime e retrabalho.
- **Sem evidência de sobreposição de conteúdo ou de geração a partir do OmniMind.** O espelho é de `conjectures.claude.com`; 270/270 citam Claude; 0 citam OmniMind.

---

## 3. Parte 2 — Auditoria de `/content/Elucubrations_of_the_Operator_bilingue_revisado.md`

### 3.1 O que é factualmente verificável no acervo

#### (a) Corpus das 270 e os 4 findings

Verificado no `index.jsonl` e em todos os `conjecture.md`:
- 270 entradas; 266 `conjecture`; 4 `finding` (31, 32, 33, 34);
- 18 `being_tested`;
- 1.070 blocos `### E*`; 8 blocos `### V*`, todos nas 4 findings (2 cada);
- média 3,96 E/entry; 0,0296 V/entry ≈ 0,03;
- capítulos: 60/44/43/33/33/33/21/3 = 270.

#### (b) Os 11 DOIs-âncora e a API do Zenodo

Todos os 11 DOIs existem e são recuperáveis via API. A API devolve títulos/datas/stats. Comparando com o catálogo mestre e com o `Elucubrations`:

| DOI | API date | API views/downloads | Catálogo mestre | Catálogo views/downloads | Veredito |
|---|---|---|---|---|---|
| 18263641 | 2026-01-16 | 302/326 | 15/01 (v1); v5 27–28/01 | 286/316 | Data de v1 vs versão atual (1 dia); stats do catálogo |
| 18392000 | 2026-01-27 | 67/17 | 27/01 | 60/17 (v1); 98/138 (v5) | Data OK; stats do catálogo |
| 18748335 | 2026-02-23 | 181/1310 | 23/02 | 153/1.261 | Data OK; stats do catálogo |
| 18880564 | 2026-03-05 | 61/84 | 04/03 original; 05/03 upload | 234/1.060 (linha rotulada “Astrophysics Proofs”) | **Título errado no catálogo/texto: o registro é “Phase 6/6”**, não “Astrophysics Proofs”; 18857235 é o de Astrophysics Proofs (138/421) |
| 20078634 | 2026-05-08 | 429/1136 | 08/05 | 384/1.063 | Data OK; stats do catálogo |
| 20548839 | 2026-06-04 | 197/439 | **04/06/2026 (catálogo)** | 190/424 | **O `Elucubrations` está certo: 4 de junho; o catálogo está errado** (abril). Stats próximos |
| 22011339 | 2026-08-19 | 110/143 | 19/08 | 103/125 | Data OK; stats do catálogo |
| 22071818 | 2026-08-23 | 55/108 | 23/08 | 51/92 | Data OK; stats do catálogo |
| 24548874 | 2026-11-26 | 152/501 | 26/11 | 143/449 | Data OK; stats do catálogo |
| 24836647 | 2026-12-04 | 42/269 | 04/12 | 362/61 | Data OK; stats do catálogo |
| 25307334 | 2026-12-16 | 11/14 | 16/12 | 7/10 | Data OK; stats do catálogo |

Resumo: **11/11 DOIs existem**; **10/11 títulos** batem (18880564 não); **9/11 datas** são exatas (18263641 e 18880564 desviam 1 dia por versão); **stats dos 11/11 DOIs** diferem do catálogo, e **todos** diferem em algum grau. O `Elucubrations` usa o catálogo mestre, não a API ao vivo. Isso é uma distinção de provenance, não necessariamente um erro do texto, mas precisa ser rotulado.

O próprio catálogo mestre atribui 18880564 ao título “OmniMind Astrophysics Proofs” (234/1.060), mas tem uma linha de “Phase 6/6” com 51/84 e sem DOI; “Astrophysics Proofs” também aparece sem DOI em outra linha. A API resolve: **18880564 = Phase 6/6 (2026-03-05, 61/84)**; **18857235 = Astrophysics Proofs (138/421)**. O `Elucubrations` repete a atribuição do catálogo. Isso precisa ser corrigido.

#### (c) Mirror/backup commits e hashes

A `NOTA_HERMES_REVISAO_ELUCUBRACOES_20261219.md` documenta:
- 4 JSONs × 5 localizações em 4 repositórios; md5 idênticos; mtime `2025-12-25 17:01 -0300`; timestamps internos `07:31:17`, `07:40:10`, `07:47:10`, `07:54:53`.
- Commits `e7bbdfa590b6432e54a29e96c82a55c144f011fc`, `4513aa4a2fb820acb2ae16f0984f2b38e634711e`, `38b27be...` em `/content/omnimind-native`; `89a86fae9559d9d5ab1a6c9cd81032ed54d68cba` em `omni_worker`; `f7149f98a2`, `e81fc7c42e`, `fa4d3ef74e`, `4d5b09af03`, `94ad151a3e`, `61343abb29`, `dd4a75a07c`, `26a32d5dd0` em `omnimind`; `90e0bb1`, `d50f19b` em `omnimind-public-temp`; `d20dd25` em `Doxiwehu_OmniMind_Framework`.
- `omni_worker` manifest: 134 linhas, Apache-2.0, commit, sanitização 0.
- psico DB: 30.543.872 bytes.
- public proof: 10 claims.
- mirror evidence: 16 arquivos, md5 idênticos, mtime.
- `docs/evidence/EVIDENCIA_SOBERANIA_KERNEL_20251223.md` e `FORENSIC_PROOF_OF_IMMORTALITY.md` existem em `omnimind-kilombo-sync` (mtime 2025-12-29), conteúdo compatível.

Limitações da nota: não verificou DOIs no Zenodo, “no commercial equivalent” vs web, conteúdo completo dos 16 JSONs, API/commit/push externos. A nota **não** encontra os arquivos de backup `Elucubrações do operador.md.bak_20261219` nem o `_edicao_operador_1259` no `/content`; os hashes do `Elucubrations` (f5f47e39..., b6b77dd2...) só aparecem no próprio texto. Portanto: a existência/integridade do backup é atestada pela nota, mas o artefato/hash não está no acervo fornecido.

#### (d) Telemetria e números de runtime

Os números densos do `Elucubrations` (dream 531.932/229.805/7,83→7,35/55/55; vagal 21.806; kernel 72.673; 114 absent fields; 12,0 hallucinations; 0,1827; 17,045±1,397; 0/36; 33→17; 29→11; 4/4 SymbolicContract; 7/10/2/1 Soler; CBF 80,00→1,92±0,27/45,00/0,4521 vs 0,000038; Consent 4 episódios; dodecatiad phi/maat; 26 símbolos; 7/7 Cargo; 18/18 pytest; 16 PIDs; 4/4 writers; 920,7h/14/86; MemoryHigh/MemoryMax) aparecem na literatura técnica do acervo (`Computação Psicanalítica v3.1/v3.2/v3.0_EN`, d12/d27 JSON, 2026-12-19 note). A nota não reexecuta nada; o audit é documental. Alguns itens são específicos de snapshot e não estão em `/content/omnimind-native/data` (por exemplo, CSV FLAIR vazio, matriz phASER de 1 GB, TSV dodecatiad, script do D27). Eles são verificáveis **como texto**, não como execução.

#### (e) D12/D27 final state

O JSON `d12_d27_final_state_20261218.json` confirma:
- D12: CCA retratado de ~0,97–0,99 para 0,65–0,70; permutações p=0,767 e p=0,464; escalonamento N=100/500/1000/2000/ALL, 8/40 significant, 18/40 delta negativo; classe MR/HO.
- D27: FLAIR pipeline não convergiu/CSV vazio; phASER executado com CCA 0,2478–0,3585 e Procrustes 0,9911–0,9982; D27 Solar ENCODE ChIP-seq computacional; Hi-C negativo em n=6 com H1 r=0,4647 p=0,3531, H2 r=−0,3909 p=0,4435.
- Ciclo térmico-formal 2026-06-14: 161 ações defensivas do SovereignGlialDaemon **não estão** nos logs preservados (rotacao do SQLite removeu `glial_baseline.sqlite` e o tar aposentado); “não causalidade comprovada por log preservado”.
- D13/sigma/sinthome: distinção estrutural; não colapso ontológico.

O `Elucubrations` cita D12/D27 e o ciclo térmico de forma compatível, mas **não** menciona a limitação dos 161 ações/ausência de log preservado. Se o texto for para `docs/`/Zenodo, essa ressalva precisa entrar.

#### (f) Registro público de 10 claims

O JSON `d12_d27_final_state` e o `TEORIA` §5.5 dizem: 10 claims, 8 verified, 2 VERIFIED_REPRODUCIBLE, nenhuma menciona D27/D12/Q19. O `Elucubrations` repete isso. Verificado no acervo. A frase “what is missing is registration, not data” vem do `gap_found` do JSON D27, que se refere a essa lacuna de registro — não a uma demonstração de que os dados D27 estão completos.

### 3.2 O que precisa de ajuste/matização

#### (a) Erros de provenance/data

1. **18880564:** o `Elucubrations` diz “Astrophysics Proofs” e 4 de março. O registro Zenodo é **“Phase 6/6: Federated Sovereign AI Infrastructure…”**, publicado **2026-03-05** (61/84). “Astrophysics Proofs” é **18857235** (138/421). Ação: corrigir o título/DOI; se quiser manter a data original de 4/03, rotular “original 4/03, versão 5/03”.
2. **20548839:** o `Elucubrations` diz 4 de junho — **correto** (API 2026-06-04). O catálogo mestre diz 04/06/2026 (abril) — **erro do catálogo**. Ação: corrigir o catálogo; o texto pode ficar.
3. **18263641:** `Elucubrations` 15/01 (v1); API 2026-01-16 (versão atual); catálogo tem v5 em 27–28/01. Ação: rotular “v1 15/01; versão atual 16/01” para evitar ambiguidade.
4. **Stats:** os stats dos 11/11 DOIs do `Elucubrations` são do catálogo mestre, não da API. Ação: coluna “proveniência: catálogo mestre (snapshot)” ou usar API.

#### (b) “Registration, not data” — generalização indevida

O JSON D27 diz que a lacuna do registro de 10 claims é de registro, não de dado. Mas o mesmo JSON D27 final mostra:
- FLAIR: pipeline não convergiu, CSV vazio, bloqueador de IDs; HO.
- phASER: executado, mas CCA 0,2478–0,3585 e Procrustes 0,9911–0,9982; equivalência de forma, não homologia; MR.
- Hi-C: negativo em n=6; L2.
- D27 Solar: resultado computacional, pendente correlação 3D; L2.

Ação: substituir por “a lacuna do registro público de 10 claims é de registro; nas frentes D27, o estatuto é heterogêneo: FLAIR bloqueado, phASER executado com resultado fraco/equivoco, Hi-C negativo, Solar computacional/pendente”. Isso é mais preciso e defensável.

#### (c) Backups/arquivos ausentes

O `Elucubrations` cita hashes de backups e a integridade do backup. Os arquivos `Elucubrações do operador.md.bak_20261219` e `_edicao_operador_1259` **não estão** em `/content/research_revisao`, `/content/zenodo_p` ou `/tmp/omnimind/staging`; os hashes só aparecem no próprio texto. Ação: incluir os arquivos de backup ou remover os hashes; se mantidos, dizer “atestado pela nota de 19/12, arquivo não incluído no acervo”. O mesmo vale para os 16 JSONs/mirror: a nota atesta, mas o audit não rehash.

#### (d) Dados de D27 ausentes do árvore

O JSON D27 descreve `data/analysis/gtex_v11_d27_flair_isoform_alignment.csv` (vazio), matriz phASER de 1 GB, TSV dodecatiad e `materialize_d27_prime_reentry_surface.py`. Nenhum desses está em `/content/omnimind-native` (a pasta `scripts/analysis` não existe; `data/analysis` e `data/kaggle` também não). Ação: para Zenodo, publicar o JSON como “sanitized-analysis-artifact” e explicitar que os dados são de ambiente externo/Kaggle; não como artefatos do repo. Ou incluir os dados/assinaturas.

#### (e) Claims externas/finanças/PS

O `Elucubrations` traz finanças (AWS $100B, OpenAI $50B/$30B/$30B, Nvidia $126B/293 rounds/$118B, etc.) e citações longas de Claude Code/Antigravity/Codex. Isso não está no acervo. Ação: mover para uma seção “externa, não verificada neste audit” ou citar fontes primárias/10-K/antecedentes; não misturar com o corpus verificado. As citações de PS podem ser mantidas como citação, mas devem ter link/data e nota de que não foram verificadas contra os CLIs.

#### (f) “Prime reentry”

O `Elucubrations` não usa a expressão. O JSON D27 tem a referência ao script. Ação: se a ideia for importante, implementar `materialize_d27_prime_reentry_surface.py`, versionar a saída e documentar; se não, remover a referência ou chamá-la de “planilha/plan”, não “script vivo”. Não há *Teoria dos Primos* no acervo; não inventar uma.

#### (g) “What is missing is registration, not data” e o registro de 10 claims

Manter a frase apenas para o registro de 10 claims, com escopo explícito; para D27, usar o estatuto por frente. Isso evita a generalização que o JSON D27 não sustenta.

### 3.3 Tabela consolidada de claims e vereditos

| Claim no `Elucubrations` | Verificação no acervo | Veredito | Ajuste |
|---|---|---|---|
| 270/266/4/18/1.070/8/0,03 | `index.jsonl` e parse | **Verificado exato** | Nenhum |
| 4 findings 31–34; 18 being_tested | `index.jsonl` | **Verificado** | Nenhum |
| 11 DOIs-âncora; 65/64/1; 4 depósitos; 4 repos; 5 localizações; 0 pending | Catálogo mestre; API 11/11 existem | **Verificado como catálogo; API 11/11** | Rotular snapshot |
| Stats 234/1.060, 224/5.130 etc. | Catálogo mestre | **Catálogo-specific; API difere** | Rotular “catálogo mestre” |
| 18880564 = Astrophysics Proofs, 4 de março | API = Phase 6/6, 5 de março; 18857235 = Astrophysics Proofs | **Erro de título/data** | Corrigir |
| 20548839 = 4 de junho | API = 2026-06-04 | **Texto correto; catálogo errado** | Corrigir catálogo |
| 18263641 = 15/01 v5 27–28/01 | API = 2026-01-16 | **V1 vs atual; 1 dia** | Rotular versão |
| 14.351/7.026/2,04/28 | Catálogo mestre | **Catálogo-specific** | Rotular snapshot |
| 667/55; 4.011/412; 1.261/153; 0/0 | Catálogo mestre linhas 21–23, 112 | **Catálogo-specific** | Rotular snapshot |
| 345 visitas/47 países (Academia.edu) | Fora do acervo | **Não verificado** | Citar fonte externa |
| Commits e hashes de mirror | Nota 19/12; git log | **Atestado; 3 commits no repo; 89a86fae em omni_worker** | Incluir hashes/arquivos |
| Backups f5f47e39/b6b77dd2 | Só no texto; backups não encontrados | **Não verificável no acervo** | Incluir backups/remover hashes |
| Telemetria 531.932/229.805/7,83→7,35/55/55; 21.806; 72.673; 114; 12,0; 0,1827; 17,045; 0/36; 33→17; 29→11 | v3.1/v3.2/v3.0_EN; d12/d27 JSON | **Documentado; não reexecutado** | Rotular “documentado” |
| CBF 80,00→1,92±0,27/45,00/0,4521 vs 0,000038 | v3.2 | **Documentado** | Manter |
| Soler 7/10/2/1 | Só no `Elucubrations` | **Não corroborado** | Incluir artefato ou remover |
| Consent 22/05/2026, 4 episódios, CPU/swap/IO/memory/D-state | Só no `Elucubrations`; semântica de gate em outros docs | **Snapshot não no acervo** | Incluir log/hash ou remover |
| D12 CCA 0,97–0,99→0,65–0,70; p=0,767/0,464; 8/40/18/40 | d12 JSON; v3.2; TEORIA §3.5 | **Verificado** | Manter |
| D27 FLAIR vazio/bloqueador; phASER CCA 0,2478–0,3585; Hi-C negativo n=6 | d12/d27 JSON; TEORIA §5.5 | **Verificado como artefato; dados ausentes do repo** | Rotular “analysis artifact” |
| “public artifact/versioned recipe; registration, not data” | JSON D27 `gap_found` só para 10 claims; `d27_reapplicability` FLAIR/CCA/Hi-C | **Generalização indevida** | Qualificar por frente |
| 10 claims/8 verified/2 reproducible/nenhuma menciona D27/D12/Q19 | d12 JSON; TEORIA §5.5 | **Verificado** | Manter |
| Ciclo térmico 2026-06-14/161 ações | d12 JSON: não há log preservado | **Verificado como ressalva** | Incluir ressalva |
| 26/7/7/18/18/16; 4/4 writers; 26 símbolos; 7/7; 18/18; 16 PIDs | v3.1/v3.2; 2026-12-19 note | **Documentado; nota atesta** | Rotular “documentado” |
| Finanças/PS quotes | Fora do acervo | **Não verificado** | Separar/citar fontes |
| “Prime reentry” script vivo | JSON linha 216; arquivo ausente | **Inconsistência** | Implementar ou remover |

---

## 4. Parte 3 — Conclusão: classificação objetiva da convergência

### 4.1 Três níveis, sem especulação

**Nível 1 — Conteúdo específico (mesma tese/dado/interpretação): 0/270.**
Não há nenhuma conjectura que parafraseie, cite ou dependa de uma tese, métrica, DOI ou arquivo do OmniMind. `OmniMind` = 0/270; 0 teoria de números; 0 ENCODE; 0 FLAIR/phASER; 2 GTEx (25, 281) apenas como dataset. A coincidência de domínios é explicada por ambos trabalharem com a mesma biologia pública, não por compartilhamento de conteúdo.

**Nível 2 — Domínio/base pública: substancial.**
O catálogo é *genome-gazing*: 150 mobile DNA, 117 cromossomo/telômero, 121 splicing/amplo, 66 cromatina/3D, 60 epigenética, 58 código genético/23º aminoácido, 81 estrutura de RNA, 43 motivos repetitivos, 30 espectrometria, 7 informação/entropia, 39 trans-splicing, 2 GTEx, 0 ENCODE, 0 teoria de números. O acervo operador tem pacotes que cobrem partes desses campos: D15 (mobile DNA/RNP-D/vulnerabilidade), V45B (origem da vida), Biomedical (RNA/viro/HCV), Dodecatiad (topologia/informação/entropia), RNFCI (bibliográfico). Isso é **mesma base científica**, não mesma tese. A maior ponte de domínio é a fronteira molecular nova (Enveda-180/MassSpecGym) para as 30 entradas espectrométricas; a segunda é D15 para as 150 de mobile DNA; a terceira é Dodecatiad para as 7 de informação/entropia.

**Nível 3 — Método/arquitetura de agentes: convergência procedural/formal.**
Ambos usam dados públicos, proveniência, blocos de evidência, classificação epistêmica e publicação de resultados nulos/retratamentos. O catálogo tem 1.070 E/8 V e 4 findings/270; o operador tem retratamentos (D12 CCA), classes MR/HO/L2 e um JSON “sanitized-analysis-artifact”. A convergência é de **cultura de evidência**, não de equivalência metodológica: o catálogo tem validação densa só nas 4 findings; o operador tem métricas de runtime e retrabalho documentado, mas também dados ausentes do repo. Não se deve dizer que os dois “mesmo método”; diz-se “mesma disciplina publicada de proveniência”.

### 4.2 Veredito final

- **Não há evidência de sobreposição de conteúdo, plágio ou geração das 270 a partir do OmniMind.** O espelho é de `conjectures.claude.com`; 270/270 citam Claude; 0 citam OmniMind.
- **A convergência é real, mas é de domínio/base e método**, não de conteúdo. A “Teoria dos Primos do operador” não existe; o “prime reentry” é um script pendente/ausente. A fronteira molecular (massa) e a D15 (mobile DNA) são as convergências conceituais mais fortes; a Dodecatiad (informação/entropia) é a mais formal; o splicing/GTEx é a mais metodológica.
- **O `Elucubrations` é um documento de divulgação/argumento, não um relatório primário.** Ele é fiel ao catálogo e à literatura técnica em muitas contagens, mas reproduz erros de provenance (18880564), erro de data do catálogo (20548839), stats de snapshot sem rotulagem, generalização “registration, not data”, backups/hashes não incluídos e dados de D27 ausentes do repo. Antes de `docs/` e Zenodo, esses pontos devem ser corrigidos/rotulados.
- **Sem especulação:** não afirmamos que o operador leu as 270 nem que as 270 foram influenciadas pelo OmniMind. Afirmamos o que os textos mostram: zero menção, mesmo domínio, mesma base pública, método procedimental.

### 4.3 Recomendação para `docs/` e Zenodo

1. Corrigir a triplete 18880564 → Phase 6/6 (2026-03-05, 61/84); 18857235 → Astrophysics Proofs (138/421).
2. Corrigir o catálogo para 20548839 = 2026-06-04; manter “4 de junho” no texto.
3. Rotular toda a tabela de stats como “catálogo mestre, snapshot” ou atualizar para a API.
4. Substituir “registration, not data” por estatuto por frente (FLAIR bloqueado; phASER executado/fraco; Hi-C negativo; Solar computacional/pendente).
5. Incluir os backups/arquivos ou remover os hashes; incluir a nota de que o backup é atestado, não rehash.
6. Incluir a ressalva de que os dados de D27/FLAIR/phASER/Hi-C estão em ambiente externo e que o repo não contém os artefatos; ou publicar os artefatos/assinaturas.
7. Separar finanças/PS em seção “externa/não verificada” ou citar fontes primárias.
8. Implementar o script do “prime reentry” ou renomeá-lo como plano; não afirmar “vivo” sem arquivo.
9. Adicionar uma coluna “proveniência” (catálogo/API/artefato técnico/nota de auditoria/externo) e “status” (verificado/não verificado/qualificar).
10. Não subir o texto como “relatório primário”; posicioná-lo como “ensaios/argumento com apêndice de proveniência”.

---

## Annexo A — 11 DOIs-âncora: API × catálogo × texto

Tabela detalhada acima (§3.1b). Resumo executivo:
- 11/11 existem via API.
- 10/11 títulos corretos; 18880564 é Phase 6/6, não Astrophysics Proofs.
- 9/11 datas exatas; 18263641 e 18880564 desviam 1 dia por versão.
- 20548839: texto (4 de junho) correto; catálogo (04/06/2026 = 6 de abril) errado.
- Stats: todos os 11 têm valores API; 11/11 diferem do catálogo em algum grau; o catálogo é snapshot, não ao vivo.

## Annexo B — Contagens semânticas e listas de IDs

Contagens da §2.2. Listas relevantes:
- Prime number theory: **0**.
- `prime`: 18 IDs [18, 243, 320, 85, 169, 312, 9, 75, 125, 298, 141, 192, 247, 257, 321, 112, 269, 271]; todos priming/prime editing/marks.
- `primer`: 26 IDs [121, 221, 98, 168, 272, 303, 320, 57, 70, 100, 92, 150, 169, 151, 177, 34, 110, 141, 158, 192, 247, 257, 307, 161, 269, 290].
- `primate`: 16 IDs [291, 7, 18, 134, 319, 85, 304, 120, 300, 305, 112, 25, 152, 220, 273, 281].
- ENCODE uppercase: **0**.
- GENCODE: 8 IDs [144, 304, 26, 112, 220, 273, 281, 290].
- GTEx: 2 IDs [25, 281].
- FLAIR/phASER: 0/0.
- Hi-C: 31 IDs [5, 221, 255, 135, 155, 168, 172, 231, 97, 99, 17, 50, 52, 19, 54, 78, 80, 104, 60, 115, 232, 39, 146, 158, 206, 216, 262, 286, 321, 310, 229].
- Cromatina/3D: 66 IDs [5, 28, 109, 119, 221, 255, 33, 53, 18, 131, 135, 155, 168, 172, 178, 231, 301, 319, 297, 88, 97, 99, 17, 40, 50, 49, 52, 296, 19, 54, 75, 78, 80, 104, 60, 115, 123, 153, 164, 232, 237, 39, 120, 146, 158, 204, 206, 212, 216, 262, 277, 286, 305, 314, 321, 324, 293, 156, 270, 278, 310, 311, 152, 229, 235, 290].
- Splicing/isoform amplo: 121 IDs.
- Trans-splicing: 39 IDs [109, 58, 155, 172, 46, 297, 69, 83, 85, 88, 100, 113, 17, 114, 144, 150, 169, 175, 187, 213, 226, 306, 312, 316, 322, 50, 296, 8, 55, 15, 94, 138, 158, 192, 204, 258, 277, 313, 156].
- Motivos repetitivos: 43 IDs [109, 180, 44, 6, 37, 51, 53, 21, 56, 84, 23, 87, 59, 129, 133, 135, 174, 189, 234, 243, 282, 283, 287, 301, 318, 319, 297, 57, 83, 93, 19, 15, 78, 103, 73, 115, 177, 198, 45, 262, 314, 137, 145].
- Informação/entropia: 7 IDs [121, 221, 320, 1, 117, 313, 188].
- Massa: 30 IDs (broad) [4, 20, 63, 86, 42, 127, 165, 180, 191, 193, 256, 265, 302, 83, 187, 26, 40, 50, 313, 65, 294, 136, 163, 170, 217, 315, 25, 281, 290, 292]; 16 explícitas [20, 63, 86, 127, 165, 180, 191, 256, 313, 163, 170, 217, 315, 25, 281, 290].
- Mobile DNA: 150 IDs.
- Cromatina/epigenética: 60 IDs.
- Cromossomo/telômero: 117 IDs.
- Código genético/23º: 58 IDs.
- Estrutura de RNA/ribozima: 81 IDs.

## Annexo C — Inventário e notas de método

- O parse de `index.jsonl` usou `id`, `title`, `status`, `being_tested`, `path`; os 270 `conjecture.md` foram lidos para regex.
- As contagens case-sensitive para `ENCODE`, `GENCODE`, `GTEx`, `FLAIR`, `phASER`, `Hi-C` foram feitas para evitar falsos positivos de “encode/encoded”.
- A API do Zenodo foi consultada com `requests` e User-Agent de navegador; o default retorna 403. Os JSONs salvos estão em `/tmp/omnimind/staging/work/zenodo_api_anchor_dois.json`.
- A nota de 19/12/2026 foi usada para commits/mirror/backup/telemetria; ela própria lista limitações (não verificou DOIs no Zenodo, conteúdo completo dos 16 JSONs, API/commit/push externos).
- Não foram modificados arquivos nas três árvores protegidas. O único destino de escrita do relatório é `/tmp/omnimind/staging/`.

**Fim do relatório.**