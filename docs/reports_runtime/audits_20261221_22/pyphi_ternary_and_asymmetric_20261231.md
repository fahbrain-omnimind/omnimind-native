# PyPhi 2.0 (`bffcf18`) — Modalidade Ternária (`alphabet=3`) e Anel Assimétrico `1+2=3` (`N=12`)

**Data (UTC):** `2026-12-31`  
**Ambiente:** `/content/venvs/pyphi/bin/python` (`pyphi==2.0.0rc5.dev338+gbffcf18ea`, commit `bffcf18ead745db4f426e7589983766f750c9760`), `**pyphi.iit4_2026` + `mip_search="UPPER_BOUND"`, `compute="sia"`.  
**Artefato JSON:** `pyphi_ternary_and_asymmetric_20261231.json`

## 1. Modalidade Ternária (`alphabet=3`, estados `{0,1,2}` via `marginals=`)

Regra: `(x[i-1] + 2*x[i] + x[i+1]) mod 3` ($\varepsilon = 0.1$), estado `(0,)*N`, 4 workers.

| $N$ | Estados ($3^N$) | Tempo (`wall_s`) | `peak_rss_mb` | $\varphi_s$ | `intrinsic_information` | `tied_selections` |
|---:|---:|---:|---:|---:|---:|---|
| 3 | 27 | `0.311` | `427.37` | `0.456009` | `0.456009` | `[]` |
| 4 | 81 | `0.222` | `427.37` | `0.608012` | `0.608012` | `["cause_state"]` |
| 5 | 243 | `0.022` | `427.37` | `0.760015` | `0.760015` | `[]` |

**Conclusão operacional:** com $N \le 5$ ($3^5 = 243$ estados), a avaliação ternária nativa fecha em **22–311 ms**, sendo viável para timers contínuos online sem colapsar estados ternários para binário.

## 2. Anel Assimétrico `1+2=3` em $N=12$ (`2^12 = 4096` estados)

Comparação de regras não-colapsantes (evitando a porta `AND` pura que zera $\varphi_s$), estado `(0,)*12`, $\varepsilon = 0.1$, 7 workers:

| Regra | Fórmula local | Tempo (`wall_s`) | $\varphi_s$ | `intrinsic_information` | `tied_selections` |
|---|---|---:|---:|---:|---|
| `mixed_2_3_xor` | par: `x[i-1]^x[i]^x[i+1]`; ímpar: `x[i]^x[i+1]` | **`0.467`** | **`0.478999`** | `1.824037` | **`[]`** |
| `xor_plus_and_shift` | `x[i] ^ x[i+1] ^ (x[i-1] & x[i+2])` | `166.354` | `0.127359` | `0.620641` | `["cause_state"]` |

**Conclusão:** alternar acoplamento de ordem 2 e ordem 3 (`mixed_2_3_xor`) quebra a simetria linear $3 \mid N$ em $\mathbb{F}_2$, elimina os empates de `cause_state` (`tied_selections=[]`), mantém $\varphi_s = 0.479 > 0$ e reduz o tempo em $N=12$ de `82.2 s` para **`0.467 s`**.
