# Perfis Completos da Dodecatíade (Todos os 15 Elementos `D15`) por Setor e Catálogo Real (2026)

- **Data UTC:** `2026-11-19T20:58:47.970723+00:00`
- **Tempo de execução:** `4.48s`
- **Elementos medidos (12 Casas + 3 Overlay D15, todos em `[0, 1]`)**: `phi`, `psi`, `sigma`, `epsilon`, `lambda`, `axe`, `cplit`, `aleph`, `maat`, `omega`, `gamma`, `zeta`, `isfet`, `rekh`, `seshet` (usando exatamente as equações de `isfet`, `rekh` e `seshet` de `crates/omnimind-integration-loop/src/loop_engine.rs:1282-1292`).

## Tabela Geral — Médias dos 15 Elementos por Setor/População

| Catálogo | Setor / Grupo | N | `phi` | `psi` | `sigma` | `epsilon` | `lambda` | `axe` | `cplit` | `aleph` | `maat` | `omega` | `gamma` | `zeta` | `isfet` | `rekh` | `seshet` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `SDSS_DR17_Master` | `GALAXY` | 1,226,061 | 0.243 | 0.212 | 0.866 | 0.155 | 0.535 | 0.295 | 0.007 | 0.587 | 0.496 | 0.215 | 0.556 | 0.135 | 0.342 | 0.699 | 0.497 |
| `SDSS_DR17_Master` | `QSO` | 629,921 | 0.250 | 0.571 | 0.638 | 0.178 | 0.114 | 0.416 | 0.054 | 0.124 | 0.496 | 0.611 | 0.652 | 0.405 | 0.355 | 0.493 | 0.459 |
| `SDSS_DR17_Master` | `STAR` | 295,684 | 0.380 | 0.000 | 0.908 | 0.359 | 0.267 | 0.371 | 0.035 | 0.283 | 1.000 | 0.000 | 0.000 | 0.000 | 0.095 | 0.810 | 0.418 |
| `SDSS_DR19_APOGEE` | `APOGEE_GIANT` | 200,585 | 0.385 | 0.191 | 0.933 | 0.803 | 0.778 | 0.040 | 0.009 | 0.590 | 0.578 | 0.427 | 0.312 | 0.766 | 0.456 | 0.758 | 0.646 |
| `SDSS_DR19_APOGEE` | `APOGEE_MAIN_SEQ` | 176,724 | 0.814 | 0.326 | 0.815 | 0.775 | 0.432 | 0.339 | 0.053 | 0.541 | 0.712 | 0.757 | 0.219 | 0.336 | 0.375 | 0.729 | 0.679 |
| `NASA_Exoplanets` | `EXOPLANET_MAAT_CIRCULAR` | 3,960 | 0.342 | 0.396 | 0.850 | 0.320 | 0.675 | 0.568 | 0.011 | 0.718 | 0.989 | 0.957 | 0.011 | 0.283 | 0.088 | 0.865 | 0.859 |
| `NASA_Exoplanets` | `EXOPLANET_GAMMA_ECCENTRIC` | 1,208 | 0.644 | 0.310 | 0.850 | 0.126 | 0.553 | 0.228 | 0.299 | 0.731 | 0.701 | 0.446 | 0.299 | 0.091 | 0.256 | 0.781 | 0.618 |
| `ESA_Euclid_DR1_QSO` | `EUCLID_DR1_QSO_MID_Z` | 32,012 | 0.579 | 0.374 | 0.067 | 0.696 | 0.000 | 0.500 | 0.314 | 0.502 | 0.723 | 0.350 | 0.336 | 0.235 | 0.387 | 0.351 | 0.280 |
| `ESA_Euclid_DR1_QSO` | `EUCLID_DR1_QSO_HIGH_Z` | 24,043 | 0.517 | 0.867 | 0.074 | 0.566 | 0.000 | 0.500 | 0.291 | 0.369 | 0.256 | 0.902 | 0.826 | 0.670 | 0.632 | 0.188 | 0.400 |

## Leitura Comparativa dos 15 Elementos

1. **Em vez de apenas `phi`, toda a matriz `15D` separa os regimes físicos**:
   - **Galáxias (`SDSS DR17`)** concentram **`aleph`** (densidade/dispersão estelar) e **`lambda`** (gradiente de cor `g-r`) mantendo **`rekh`** (integridade arquival) elevado;
   - **Quasares (`SDSS DR17` & `Euclid DR1 High-z`)** elevam simultaneamente **`psi`**, **`omega`**, **`gamma`**, **`zeta`** e **`isfet`** (tensão/entropia de alto redshift), com `Euclid High-z` ($z \ge 3.0$) atingindo os maiores valores de **`zeta`** e **`psi`**;
   - **Estrelas (`SDSS DR17 STAR` & `DR19 APOGEE`)** maximizam **`maat`** (equilíbrio cinemático) e **`rekh`**, enquanto **`Exoplanetas circulares (e <= 0.1)`** contrastam diretamente com **`Exoplanetas excêntricos (e > 0.1)`** em **`maat`**, **`omega`** vs **`gamma`**, **`cplit`** e **`isfet`**.
