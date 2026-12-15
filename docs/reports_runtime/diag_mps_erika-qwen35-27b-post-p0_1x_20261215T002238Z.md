# Psicodiagnóstico-V + MPS + TwoNN (erika-qwen35-27b-post-p0, 1x, max_tokens=1536) — 20261215T002238Z

Snapshots JSON: `$OMNIMIND_AUDIT_DIR/snapshots/erika-qwen35-27b-post-p0_20261215T002238Z`

## Agregado por tarefa

| Task | Score (mean±std) | chi_eff (mean±std) | TwoNN (mean±std) | χ=4 fidelity | Latency mean | Truncated | With `<think>` |
|---|---:|---:|---:|---:|---:|---:|---:|
| cognitivo_wcst | 55.0±0.0 | 10.4691±0.0 | 4.6471±0.0 | 0.745622 | 117.27s | 1/1 | 0/1 |
| cognitivo_stroop | 100.0±0.0 | 9.185±0.0 | 5.1106±0.0 | 0.73805 | 15.64s | 0/1 | 0/1 |
| cognitivo_nback | 91.4±0.0 | 9.992±0.0 | 5.3309±0.0 | 0.743154 | 9.36s | 0/1 | 0/1 |
| cognitivo_igt | 100.0±0.0 | 10.1641±0.0 | 4.7983±0.0 | 0.730551 | 47.16s | 0/1 | 0/1 |

## Execuções individuais

| Run | Task | Latency | Finish | Truncated | Think chars | Answer chars | Score | chi_eff | TwoNN | χ=1 | χ=4 | χ=16 | χ=32 |
|---:|---|---:|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | cognitivo_wcst | 117.27s | length | True | 0 | 4062 | 55.0 | 10.4691 | 4.6471 | 0.69346 | 0.745622 | 0.875194 | 0.958495 |
| 1 | cognitivo_stroop | 15.64s | stop | False | 0 | 335 | 100.0 | 9.185 | 5.1106 | 0.66809 | 0.73805 | 0.873039 | 0.957511 |
| 1 | cognitivo_nback | 9.36s | stop | False | 0 | 185 | 91.4 | 9.992 | 5.3309 | 0.681149 | 0.743154 | 0.872898 | 0.95863 |
| 1 | cognitivo_igt | 47.16s | stop | False | 0 | 2194 | 100.0 | 10.1641 | 4.7983 | 0.64965 | 0.730551 | 0.87064 | 0.957793 |
