# Analise Longitudinal das Series Temporais Vivas (VM Local)

Leitura somente-leitura (`?mode=ro`) dos bancos vivos em `~/.local/share/omnimind/run`.

## 1. Dodecatiade Viva (`dodecatiad_live.sqlite` — 46235 snapshots, ciclos `1..41607`)

| Janela | Ciclos | Phi (mean±std) | Psi | Sigma | Epsilon | Maat |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: |
| early_1k | 1..997 | 8.5137±0.742 | 0.5611 | 0.5173 | 0.3619 | 0.8907 |
| mid_1k | 17990..18989 | 8.8785±0.0004 | 0.555 | 0.5474 | 0.3735 | 0.8724 |
| recent_1k | 40608..41607 | 8.8785±0.0003 | 0.555 | 0.5474 | 0.3736 | 0.8724 |

- **Correlacoes (amostra espaçada n=600):** `{"phi_vs_maat": -0.9303, "phi_vs_axe": 0.9421, "phi_vs_aleph": 0.9387, "phi_vs_desire_alpha_lack": -0.9022, "betti1_vs_maat": -0.0075}`
- **Casas estendidas (amostra):** `lambda=0.609`, `axe=73.4353`, `aleph=0.5312`, `betti_1_spectral=0.1238`

## 2. Malha 464D & Fluxo 3 (`mesh/state.sqlite` — 43687 ciclos)

- **Early 1k (`1..1000`):** `loss_total=0.0±0.0`, `regimes={'estavel': 1000}`, `anchor={'none': 1000}`
- **Recent 1k (`4977..5976`):** `loss_total=0.1795±0.0235` (`0.1412..0.2714`), `false_self=0.1127`, `regimes={'estavel': 990, 'colapso': 10}`, `operators={'I': 250, 'C': 250, 'N': 250, 'R': 250}`, `anchor={'local_anchor_db:nodes+edges': 1000}`

## 3. Affect, Consciousness & Admissibility (Recentes 1k)

- **Affect (`32778` ciclos):** `basal_neg=15.708`, `basal_pos=1.292`, `soler_neg=11.568`, `soler_pos=0.432`, `frame28_entropy=3.7734`, `roundtrip_fidelity=1.0`
- **Consciousness (`32645` ciclos):** `None={}`
- **Admissibility (`16904` ciclos):** `changed_1k=0`, `active_faces=12.0`, `houses_count=59.0`, `frame_verified_rate=1.0`
