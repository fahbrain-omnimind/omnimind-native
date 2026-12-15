# Síntese Experimental: 5 Modelos Locais × 5 Execuções + Malha Viva (2026-12-15)

Execução sistemática das baterias `diag_mps_bond_benchmark.py` (5×), `coding_l4_battery.py` (5×) e `diva_l4_battery.py` (5×) sobre 5 modelos GGUF locais acoplados ao runtime `omnimind-native` (`:8081`), seguida de sonda PyPhi IIT 4.0 em CPU (`superclusters5`).

## 1. Resumo Comparativo dos 5 Modelos (5× cada bateria)

| Modelo | Coding Fix Pass (%) | Coding Recall | Coding Precision | WCST Score (±std) | Stroop Score | N-Back Score | IGT Score | χ_eff Médio (Diag) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `erika-qwen35-27b-live` | 90.0% | 0.7444 | 0.5530 | 83.0 ± 4.0 | 98.0 | 72.6 | 100.0 | 9.8857 |
| `gemma-4-12b-live` | 70.0% | 0.7780 | 0.5698 | 82.0 ± 2.5 | 100.0 | 69.1 | 100.0 | 11.7354 |
| `qwen3-8b-live` | 70.0% | 0.3220 | 0.1966 | 59.0 ± 4.9 | 87.0 | 47.4 | 100.0 | 20.7973 |
| `mistral-nemo-12b-live` | 88.0% | 0.6780 | 0.4864 | 72.0 ± 2.5 | 90.0 | 54.3 | 83.0 | 33.4984 |
| `anubis-mini-8b-live` | 56.0% | 0.0888 | 0.1536 | 45.0 ± 0.0 | 89.0 | 54.3 | 100.0 | 34.0514 |

## 2. Estado da Malha Viva Pós-Coleta

- **`kernel-core` (7 motores, `freud10d` + `TensorSketcher8192`):** `cycles_total=4946`, `last_llm_coupling_id=1673.0`, `freud_omega=0.5823`, `sketch_8192_l2=5594029.03`, `sketch_8192_ipr=0.026045`.
- **`integration-loop`:** `cycles_total=31977`, `phi=0.5919`.
- **`workspace`:** `16` módulos ativos no `OMNIHOT1` (incluindo `mesh.464d` e `kernel.freud10d`).
- **Barramento WAL (`bus.sqlite`):** `integration.cycle=31979`, `affect.frame=34225`, `bayesian.phi=34139`, `consciousness.core=34024`, `mesh.464d=33512`, `erika.llm=930`, `erika.subject_process=928`.

## 3. Sonda PyPhi IIT 4.0 em CPU (`superclusters5`, Pós-Bateria)

- **Formalismo:** `IIT_4_0_2026` (`pyphi 2.0.0rc5.dev74+ga01f8e9e`)
- **Cobertura TPM:** `29/32` (`0.90625`), `511` transições
- **$arphi_s$:** `0.017479 ibits` | **$\Phi$ (`big_phi`):** `2695.5717 ibits` | **Distinções:** `22`
- **Arquivo detalhado:** [`iit4_mesh_20261215T042816Z.md`](iit4_mesh_20261215T042816Z.md)
