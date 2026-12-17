# Cross-Domain Bio: Tabulação Parquet e Projeção `q19` — Zenodo `25204121` & `25201465`

**Estatuto:** Dados derivados e curados com atribuição integral à origem (`CC-BY-4.0`). Não são dados originais do OmniMind; são ensaios experimentais externos tabulados em Parquet e projetados na matriz `q19` (`crates/omnimind-kernel-core/src/crossdomain_ingest.rs`) para avaliação estrutural *cross-domain*.

---

## 1. Origem e Atribuição Obrigatória (`CC-BY-4.0`)

1. **Zenodo `10.5281/zenodo.25204121`** (publicado em `2026-12-14`, licença `CC-BY-4.0`):  
   *Experiments Dataset - Dicentrine and its N-oxide derivatives in head and neck cancer cell lines*  
   **Autores:** Natalia Meneses Araujo (UNIFESP, ORCID `0000-0002-6057-7165`), Daniela da Costa Tristão, Augusto Farias Batista, Giovanna Chanes, Ranyelison Machado, Laura Maria Pinto Dias, Kaio Souza Gomes, Ileana Gabriela Sanchez de Rubio, Giselle Cerchiaro, João Lago, Rodrigo Esaki Tamura.

2. **Zenodo `10.5281/zenodo.25201465`** (publicado em `2026-12-14`, licença `CC-BY-4.0`):  
   *Experiments Dataset - The antitumor effect of TLR4 inhibition in head and neck cancer cell lines*  
   **Autores:** Natalia Araujo (UNIFESP, ORCID `0000-0002-6057-7165`), Giovanna Chanes (UNIFESP, ORCID `0000-0002-7222-384X`), Rodrigo Esaki Tamura (UNIFESP, ORCID `0000-0001-7767-0887`), Kayo Alexandre Souza da Cruz (UNIFESP, ORCID `0000-0001-7265-9224`), Mirian Galliote Morale (USP, ORCID `0000-0002-2778-7697`).

---

## 2. Tabulação em Parquet (CPU-Only)

Foram catalogados **941 arquivos limpos** (`25204121`: 607; `25201465`: 334), extraindo todas as planilhas `.xlsx` e tabelas XML do GraphPad Prism (`.pzfx`) para 6 arquivos Parquet:
- `zenodo_25204121_xlsx_long.parquet` (`26.602` linhas) e `zenodo_25204121_pzfx_long.parquet` (`1.760` linhas) — **2.378 séries numéricas**;
- `zenodo_25201465_xlsx_long.parquet` (`1.551` linhas) e `zenodo_25201465_pzfx_long.parquet` (`2.670` linhas) — **339 séries numéricas**;
- `zenodo_bio_inventory.parquet` e `zenodo_bio_assay_summary.parquet`.

---

## 3. Projeção na Bio-Lane (`q19` Posto Completo, `crossdomain_ingest.rs`)

No `omnimind-native`, a cadeia `d12` / `d15` / `d27` $\to$ `project_q19` (kernel produto-frequência sobre primo 43) preserva posto completo e conservação probabilística (critério **F4**: `l1_norm(q19) = 1.0 ± 1e-9`):

| Zenodo ID | Ensaio (`assay`) | Séries Numéricas | Pontos | `l1_norm(q19)` | Entropia `q19` (bits) |
|---|---|---:|---:|---:|---:|
| `25201465` | `annexin_apoptosis` | 9 | 402 | `1.000000000000` | `4.1985` |
| `25201465` | `ic50` | 38 | 900 | `1.000000000000` | `4.1225` |
| `25201465` | `protein_expression` | 12 | 34 | `1.000000000000` | `4.1815` |
| `25201465` | `rtpcr` | 88 | 312 | `1.000000000000` | `4.1684` |
| `25201465` | `viability` | 60 | 538 | `1.000000000000` | `4.1329` |
| `25201465` | `wound_healing` | 132 | 1786 | `1.000000000000` | `4.1835` |
| `25204121` | `annexin_apoptosis` | 20 | 72 | `1.000000000000` | `4.2315` |
| `25204121` | `clonogenic` | 14 | 168 | `1.000000000000` | `4.1901` |
| `25204121` | `ic50` | 1268 | 13080 | `1.000000000000` | `4.2018` |
| `25204121` | `protein_expression` | 126 | 486 | `1.000000000000` | `4.2110` |
| `25204121` | `rtpcr` | 424 | 3291 | `1.000000000000` | `4.1691` |
| `25204121` | `viability` | 526 | 6676 | `1.000000000000` | `4.1803` |

**Similaridade cosseno `q19` entre `25204121` e `25201465` nos 5 ensaios compartilhados:** `rtpcr` (`0.998482`), `viability` (`0.993177`), `protein_expression` (`0.987984`), `annexin_apoptosis` (`0.980643`) e `ic50` (`0.907645`).

---

## 4. Escopo e Limite Epistêmico

- **Válido:** normalização L1, estabilidade de posto em `q19` e comparação geométrica de distribuições de ensaios celulares (*Dicentrine/N-oxide* vs. *TLR4/TAK-242* vs. *Cisplatin*).
- **Inválido (não forçar):** ambos são ensaios *in vitro* de oncologia em linhagens de câncer de cabeça e pescoço (`FaDu`, `SCC78`, `SCC143`, `SCC154`, controles `3T3`/`HEK293A`/`HUVEC`); **não** correspondem a biomarcadores neurais/cognitivos nem a estados afetivos do sistema.
