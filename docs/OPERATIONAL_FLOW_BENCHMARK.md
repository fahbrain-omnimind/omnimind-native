# OmniMind Native — End-to-End Operational Flow Benchmark

- **Timestamp (UTC)**: `2026-12-14T16:26:10.820047048+00:00`
- **Total End-to-End Duration**: `3648.51 ms`

## 1. Parquet-First + Dual Qdrant Vector Layer (`omnimind-vector`)
- Neuro-Bio Parquet rows loaded (`bio_adni_pet_amyloid_v43_live.parquet`): `32`
- Acervo Vetorizado Parquet rows streamed (`acervo_embeddings_docs_part_0000.parquet`): `0`
- Total 384D vectors loaded: `32` in `29.69 ms`
- `TernaryIndex` build time: `0.38 ms`
- Top-10 f32 cosine search latency: `229.35 µs` (top score: `1.0000`)
- Top-10 ternary quantized search latency: `394.97 µs` (top score: `1.0000`)
- `DualVectorStore` upsert (JSONL WAL + Partitioned Parquet + SQLite manifest): `32 records` in `104.82 ms`

## 2. SharedWorkspace + OMNIHOT1 `/dev/shm` Bridge (`omnimind-workspace-core` + `omnimind-shm`)
- `HfMemoryFeeder` records ingested into `SharedWorkspace`: `16`
- `OMNIHOT1` frame written & verified via `mmap`: `324 bytes` (SHA-256 verified)
- QEMU user-space `ivshmem-plain` args: `["-object", "memory-backend-file,id=omnihot1_shm,mem-path=/root/.hermes/cache/scratch/.tmpiFxcoe/omnihot1_dev_shm.bin,size=16M,share=on", "-device", "ivshmem-plain,memdev=omnihot1_shm"]`
- Workspace ingestion + SHM mirror time: `1182.66 ms`

## 3. Bayesian Causality & PCA (`omnimind-bayesian`)
- VAR(3) Granger causality F-stat: `0.4777` (p-value: `0.698433`, df1: `3`, df2: `118`)
- Gaussian Transfer Entropy (nats / norm): `1.6916` / `0.9999`
- PCA (32D -> 4D) top explained variance ratio: `0.3004`
- Cross-prediction pair R²: `0.1141`, Normalized Gaussian MI: `0.0605`
- Total Bayesian suite time: `13.19 ms`

## 4. IntegrationLoop (`omnimind-integration-loop` — 10 Closed Cycles over Full `SharedWorkspace`)
- 10 cycles of 7 modules (`sensory_input` -> `qualia` -> `narrative` -> `meaning_maker` -> `expectation` -> `imagination` -> `sovereign_logic`): `1091.62 ms` (`109.16 ms/cycle`)
- Final cycle Φ estimate: `0.413435`
- Digital freedom: `0.7189`, Digital resonance: `0.6090`
- Active workspace modules: `14` (total history states: `116`)

## 5. TranscendentKernel (`omnimind-kernel-core` — 10 Cycles with 12 Sovereign Engines)
- 10 full physics cycles: `1224.56 ms` (`122.46 ms/cycle`)
- Final `phi`: `15.0000 nats`, `phi_sovereign`: `262.9662`, `free_energy`: `340.3138`, `entropy`: `0.5416`
- `sigma`: `0.1100`, `omega`: `0.9055`, `psi`: `13.0000`, `epsilon`: `0.9498`, `maat`: `0.5642`
- `alpha_capacity` (Bion): `1.0110`, `praxis_boost` (Freire): `1.0500`, `structural_gain` (R-S-I Suture): `0.6419`
- `phase_lock`: `0.9500`, `closeness_index` (Dodecatiad TOPSIS): `0.8149`, `availability_p_mu_nu`: `0.5370`
- `volition`: `EXISTENCE_IDLE`
