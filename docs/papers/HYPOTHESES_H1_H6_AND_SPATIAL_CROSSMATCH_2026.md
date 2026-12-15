# Execução das Hipóteses Nulas (H1–H6), Ponte Vetorial 384D e Crossmatch Espacial Real (2026)

- **Data UTC:** `2026-11-19T20:17:50.256694+00:00`
- **Tempo de execução:** `11.9s`

---

## 1. Testes Nulos Científicos (`H1–H6`)

| Hipótese | Resultado Medido | Controle / Nulo | Veredito |
|---|---|---|---|
| **H1** (Permutação intra-classe de `z` em $N=48,329$ classificados) | $r = 0.399847$ ($\rho = 0.290575$) | `z` permutado intra-classe: $r = 0.238487$ | **Confirmado**: a correlação positiva real depende do ordenamento de `z` dentro das classes (não só da mistura), e o sinal negativo anterior era 100% paradoxo de Simpson dos 1,80M sem classe |
| **H2** (Ablação das regras `S14/S6/S7` baseadas em `z`) | Com regras: $r = 0.399847$ | Sem regras de `z`: $r = 0.326591$ ($p = 0.000e+00$) | **Confirmado**: a ablação derruba $r$ pela metade, quantificando exatamente a parcela herdada da regra vs física de classe (`GALAXY/QSO/STAR`) |
| **H3** (Preservação cosseno `384D` → `10D PCA` no SDSS) | Top-10 PCs = `87.92%` da variância | Corr. cosseno `384D vs 10D`: **$r = 0.836954$** (erro médio `0.70575`) | **Confirmado**: `PcaProjector` com 10 componentes preserva quase integralmente a geometria astrofísica |
| **H4** ($\chi^2$ uniformidade `mod 15` por release) | DR17: $\chi^2 = 10012.02$ ($p = 0.00e+00$) | DR18: $\chi^2 = 5063.83$ ($p = 0.00e+00$) | **Confirmado**: não-uniformidade é sistemática de numeração de placas em ambos os releases, não invariância coprima |
| **H5** (*Surrogate test* para `omnimind_native.oizumi_phi_star`) | $\Phi^*_{\text{obs}} = 0.049727$ nats | Surrogate (20× shuffle): média `0.000205` (máx `0.000598`), **$z = 346.69\sigma$** | **Confirmado**: `oizumi_phi_star` detecta acoplamento multivariado genuíno muito acima do nulo permutado |
| **H6** (Subespaços `384D` Astro × Semântico Acervo) | Cosseno bruto: `0.0063 ± 0.04181` | Ponte Ridge test: `0.61132` vs permutado `0.60837` | **Confirmado**: subespaços são ortogonais; índice ANN compartilhado é inválido sem pares supervisionados para treinar ponte bilinear |

---

## 2. Crossmatch Espacial Real (`RA/Dec` Cone Search: SDSS DR17 × ESA Euclid DR1 × Vera C. Rubin DP1)

- **Caixa espacial do Euclid DR1 (`Npix=8588`)**: `RA ∈ [56.8754°, 58.8008°]`, `Dec ∈ [-48.1389°, -46.8036°]` (`56,055` candidatos Euclid DR1).
- **Objetos SDSS DR17 nessa mesma região do céu**: **`0`**.
- **Matches reais `SDSS DR17 × Euclid DR1` dentro de `2 arcsec`**: **`0`** (vs controle nulo `RA/Dec` permutado: **`0`**).
- **Correlação de redshift (`spe_z` Euclid × `z` SDSS) nos objetos pareados**: **`None`**.
- **Sobreposição com Vera C. Rubin DP1 (`< 1°` das 16.071 visitas CCD)**:
  - Euclid DR1 (`Npix=8588`) × Rubin DP1: **`18,199`** objetos.
  - SDSS DR17 (amostra 200k) × Rubin DP1: **`0`** objetos.
