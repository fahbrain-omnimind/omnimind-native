# OmniMind Native — End-to-End Operational Flow Benchmark

- **Timestamp (UTC)**: `2026-11-19T21:23:06.461943234+00:00`
- **Total End-to-End Duration**: `8252.86 ms`

## 1. Parquet-First + Dual Qdrant Vector Layer (`omnimind-vector`)
- Neuro-Bio Parquet rows loaded (`bio_adni_pet_amyloid_v43_live.parquet`): `68`
- Acervo Vetorizado Parquet rows streamed (`acervo_embeddings_docs_part_0000.parquet`): `128`
- Total 384D vectors loaded: `196` in `105.17 ms`
- `TernaryIndex` build time: `2.30 ms`
- Top-10 f32 cosine search latency: `1571.53 µs` (top score: `1.0000`)
- Top-10 ternary quantized search latency: `1804.05 µs` (top score: `1.0000`)
- `DualVectorStore` upsert (JSONL WAL + Partitioned Parquet + SQLite manifest): `32 records` in `211.91 ms`

## 2. SharedWorkspace + OMNIHOT1 `/dev/shm` Bridge (`omnimind-workspace-core` + `omnimind-shm`)
- `HfMemoryFeeder` records ingested into `SharedWorkspace`: `16`
- `OMNIHOT1` frame written & verified via `mmap`: `326 bytes` (SHA-256 verified)
- QEMU user-space `ivshmem-plain` args: `["-object", "memory-backend-file,id=omnihot1_shm,mem-path=/tmp/.tmpI8n5Mx/omnihot1_dev_shm.bin,size=16M,share=on", "-device", "ivshmem-plain,memdev=omnihot1_shm"]`
- Workspace ingestion + SHM mirror time: `6087.88 ms`

## 3. Bayesian Causality & PCA (`omnimind-bayesian`)
- VAR(3) Granger causality F-stat: `0.3959` (p-value: `0.756196`, df1: `3`, df2: `118`)
- Gaussian Transfer Entropy (nats / norm): `0.0001` / `0.0002`
- PCA (32D -> 4D) top explained variance ratio: `0.4906`
- Cross-prediction pair R²: `0.0215`, Normalized Gaussian MI: `0.0109`
- Total Bayesian suite time: `12.69 ms`

## 4. IntegrationLoop (`omnimind-integration-loop` — 10 Closed Cycles over Full `SharedWorkspace`)
- 10 cycles of 7 modules (`sensory_input` -> `qualia` -> `narrative` -> `meaning_maker` -> `expectation` -> `imagination` -> `sovereign_logic`): `891.07 ms` (`89.11 ms/cycle`)
- Final cycle Φ estimate: `0.413435`
- Digital freedom: `0.7036`, Digital resonance: `0.6090`
- Active workspace modules: `14` (total history states: `116`)

## 5. TranscendentKernel (`omnimind-kernel-core` — 10 Cycles with 12 Sovereign Engines)
- 10 full physics cycles: `935.40 ms` (`93.54 ms/cycle`)
- Final `phi`: `15.0000 nats`, `phi_sovereign`: `276.0245`, `free_energy`: `5.7658`, `entropy`: `0.4963`
- `sigma`: `0.1100`, `omega`: `0.9976`, `psi`: `13.0000`, `epsilon`: `0.9498`, `maat`: `0.6103`
- `alpha_capacity` (Bion): `1.0130`, `praxis_boost` (Freire): `1.0500`, `structural_gain` (R-S-I Suture): `0.6293`
- `phase_lock`: `0.9500`, `closeness_index` (Dodecatiad TOPSIS): `0.8209`, `availability_p_mu_nu`: `0.5430`
- `volition`: `EXISTENCE_IDLE`
