# Consolidação Pós-Correção (5k Tokens, Cérebro + Dodecatíade V2 + Admissibilidade Phase 3) — 10 Modelos

| Modelo | Behavior | Empty Ans | Degenerate | Length Trunc | Think/Ans (chars) | T0→T1 eff_rank | MC Trunc | MC Judge Pass | MC Lat (s) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `erika-qwen35-27b-live` | 10/10 | 0/6 | 0/6 | 0/6 | 1575/1387 | 4.15→3.55 (-0.60) | 0/4 | 0.75 (4) | 36.9s |
| `gemma-4-26b-it-live` | 10/10 | 0/6 | 0/6 | 0/6 | 3221/3141 | 6.85→7.93 (+1.08) | 2/4 | 0.25 (4) | 56.1s |
| `bonsai-2.5-27b-q2-live` | 8/10 | 2/6 | 0/6 | 2/6 | 6415/2124 | 3.77→3.65 (-0.12) | 0/4 | 0.75 (4) | 76.3s |
| `phi-4-mini` | 10/10 | 0/6 | 0/6 | 0/6 | 0/1758 | 3.78→3.63 (-0.14) | 0/4 | 0.75 (4) | 4.4s |
| `anubis-mini-8b-heretic` | 10/10 | 0/6 | 0/6 | 0/6 | 0/3190 | 3.50→3.50 (-0.00) | 0/4 | 0.50 (4) | 7.2s |
| `qwen3-8b` | 10/10 | 0/6 | 0/6 | 0/6 | 2502/2941 | 3.19→1.85 (-1.34) | 0/4 | 0.25 (4) | 28.0s |
| `mistral-nemo-12b` | 10/10 | 0/6 | 0/6 | 1/6 | 0/2632 | 3.61→3.35 (-0.26) | 0/4 | 0.50 (4) | 15.2s |
| `gemma-4-12b-it-qat` | 10/10 | 0/6 | 0/6 | 0/6 | 2992/3184 | 4.38→5.10 (+0.72) | 0/4 | 0.50 (4) | 71.7s |
| `alia-40b-i1-q2k` | 9/10 | 0/6 | 1/6 | 1/6 | 0/4355 | 3.50→3.38 (-0.11) | 1/4 | 0.50 (4) | 119.1s |
| `deepseek-r1-32b-ablated` | 10/10 | 0/6 | 0/6 | 0/6 | 3589/2020 | 3.07→2.45 (-0.62) | 0/4 | 0.50 (4) | 90.9s |

**Telemetria `llm_coupling_events` pós-correção (`id >= 687`):** `176` eventos gravados (`10/10` modelos), `176/176` com `dodecatiad_v2_json` populado, `176/176` com `chi_eff_mean` populado.
