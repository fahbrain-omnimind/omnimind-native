# Qdrant Genetic Rust Adapter

## Purpose

Native Rust adapter for vector search (Qdrant collections, cosine/ternary similarity) and neuro/genetic processing (BICAN/BHA2/parquet/npz). Replaces Python hot paths from `sync_memories.py`, `scientific_knowledge_graph.py`, and the Qdrant/SQLite sync repair component with a typed, zero-copy Rust layer.

## Context (Python sources)

- `src/autopoietic/repairs/modulo_autopoiesis_data_repair_omnimind-qdrant-sqlite-sync.service.py` — daily Qdrant↔SQLite mirror; integrity signature `sha256` over JSON payload.
- `src/maintenance/sync_memories.py` — Bridge of Memory: scroll Qdrant (hot) → insert Milvus (cold); tracks `memory_bridge_state.json` with `last_sync_timestamp`.
- `src/tensor_soberano/scientific_knowledge_graph.py` — `ScientificNode`/`ScientificEdge` with 128D hash embeddings or MiniLM; Qdrant holds 330k+ vectors; node/edge types; SCC refinement on EXTENDS.

## Crate layout

```
crates/qdrant-genetic-adapter/
  Cargo.toml
  src/
    lib.rs
    qdrant/        # client + collections + scroll/search
    similarity/    # cosine + ternary
    genetic/       # BICAN/BHA2 loaders + parquet/npz
    bridge/        # hot↔cold sync state
    graph/         # scientific knowledge graph nodes/edges
    integrity.rs   # sha256 signature verify
```

## Dependencies

- `qdrant-client` (gRPC), `tokio`, `serde`, `serde_json`, `arrow`/`parquet`, `ndarray`, `ndarray-npy`, `rayon`, `sha2`, `thiserror`, `tracing`.

## Vector search (Qdrant)

### Collections

- `memories` (hot): points `{id, vector: f32[384], payload: {text, ts, source}}`.
- `scientific_graph`: points `{id, vector: f32[128|384], payload: {node_id, node_type, name, content[:500]}}`.
- `tensores` (optional): `{id, vector, payload: {tensor_id, model}}`.

Distance: `Cosine`. Create with `on_disk_payload=true`, `hnsw_config {m:16, ef_construct:100}`.

### Operations

- `scroll(collection, filter, limit, offset)` → `Vec<Point>` with cursor.
- `search(collection, vector, top_k, filter)` → ranked `Vec<ScoredPoint>` (cosine).
- `upsert(collection, points)` batched 256.
- `delete(collection, ids)`.
- Ternary similarity: post-process top-k with ternary quantization `{−1,0,+1}` dot product for speed; expose `search_ternary(collection, ternary_vec, top_k)`.

### Similarity functions

- `cosine(a: &[f32], b: &[f32]) -> f32` (normalized inputs fast path).
- `ternary_encode(v: &[f32], threshold: f32) -> Vec<i8>` with values −1/0/+1.
- `ternary_dot(a: &[i8], b: &[i8]) -> i32` (SIMD via `std::simd`/`rayon`).

## Neuro/Genetic processing

### BICAN / BHA2

- Loaders for BICAN brain cell atlas and BHA2 (Brain Health Atlas) parquet/npz.
- `BicanRecord { cell_id, region, gene_expr: Vec<f32>, metadata }`.
- `Bha2Record { subject, biomarker, value, unit }`.
- Async streaming reader via `parquet::arrow::arrow_reader::ParquetRecordBatchReader`.

### Parquet/npz

- `read_parquet(path) -> RecordBatch` (arrow).
- `read_npz(path) -> NpzArchive` mapping arrays by name (`ndarray-npy`).
- `write_parquet(path, batches)` with zstd compression.
- Genetic tensors: `.qtn`/`.npz` → `ndarray::ArrayD<f32>`; batch normalize + L2.

### Processing pipeline

1. Ingest BICAN/BHA2 parquet/npz → typed records.
2. Compute embeddings (MiniLM via ONNX Runtime or hash fallback 128D).
3. Upsert to Qdrant `scientific_graph` / `memories`.
4. Genetic operators: selection (top-k by cosine), crossover (vector average), mutation (gaussian noise σ=0.01) on tensor vectors; produce offspring tensors.

## Bridge (hot↔cold sync)

Mirror `sync_memories.py`:

- `SyncState { last_sync_ts: f64 }` persisted to `memory_bridge_state.json`.
- `sync(qdrant, milvus)`:
  1. read last_sync_ts.
  2. scroll Qdrant `memories` where `ts > last_sync_ts`.
  3. batch insert into Milvus (cold) collection `memories_cold`.
  4. update state file.
- Expose `--dry-run` flag (health check only).

Milvus client: `milvus-sdk-rust` or gRPC; fallback HTTP.

## Graph (scientific knowledge)

Port `ScientificNode`/`ScientificEdge`:

- `Node { id, node_type: enum, name, content, metadata: serde_json::Value, embedding: Vec<f32>, ts }`.
- `Edge { source, target, edge_type: enum, weight: f32, metadata }`.
- `KnowledgeGraph { nodes: HashMap<String,Node>, edges: Vec<Edge>, adjacency: HashMap<String,HashSet<String>> }`.
- `compute_embedding(text) -> Vec<f32>`: hash fallback (sha512 → 128D) or ONNX MiniLM.
- `add_node(node, is_forensic)` ethical filter hook (trait `EthicalFilter`).
- `refine_pseudo_transitive(edge_type)` Tarjan SCC + remove lowest reliability edge.
- `export_graph(path)` JSON.
- `strange_loop_cycle()`.

## Integrity

Port repair signature: `verify_integrity(payload: &Value, signature: &str) -> bool` comparing `"{component}:{sha256(json(payload))}"`.

## CLI / service

Binary `qdrant-genetic-adapter` with subcommands:
- `serve` — gRPC/HTTP server for search + sync.
- `sync-memories [--dry-run]`
- `build-graph [--refine]`
- `ingest --source bican|bha2 --path ...`
- `search --collection ... --query ... --top-k 10 [--ternary]`

## Error handling

`thiserror` enum `AdapterError { Qdrant, Milvus, Io, Parquet, Npz, Embedding, Integrity, State }`.

## Testing

- Unit: cosine/ternary, SCC refinement, integrity verify, npz roundtrip.
- Integration: Qdrant testcontainer scroll/search; parquet ingest.

## Performance targets

- Search 330k vectors top-10 < 20ms (HNSW).
- Ternary post-filter < 5ms.
- Sync 10k memories < 2s.
- Graph export 10k nodes < 500ms.
