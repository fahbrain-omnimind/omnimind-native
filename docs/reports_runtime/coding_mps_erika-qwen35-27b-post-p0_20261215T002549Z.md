# Coding & Compilation + MPS + TwoNN (erika-qwen35-27b-post-p0) — 20261215T002549Z

Summary: Recall=0.722, Precision=0.508, FixPass=90.0%, Truncated=0

| Case | Class | Recall | Precision | Fix OK | Detail | chi_eff | TwoNN |
|---|---|---:|---:|---|---|---:|---:|
| c01 | syntax | 1.0 | 1.0 | True | ok | 13.3845 | None |
| c02 | import | 1.0 | 0.667 | True | ok | 13.0341 | None |
| c03 | boundary | 0.5 | 0.5 | True | ok | 13.0354 | None |
| c04 | operator | 0.0 | 0.0 | False | is_adult boundary failed | 12.3284 | None |
| c05 | semantics | 1.0 | 0.667 | True | ok | 12.4381 | None |
| c06 | resource | 1.0 | 0.25 | True | ok | 13.6869 | None |
| c07 | security | 1.0 | 0.5 | True | ok | 11.0129 | None |
| c08 | robustness | 1.0 | 0.5 | True | ok | 12.6124 | None |
| c09 | logic | 0.0 | 0.0 | True | ok | 12.178 | None |
| c10 | control | None | 1.0 | True | ok | 12.8523 | None |
