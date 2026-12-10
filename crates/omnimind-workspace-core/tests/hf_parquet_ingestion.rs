// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Real Parquet ingestion from `/content/hf_data` via `HfMemoryFeeder`.
//! Verifies: recursive discovery, per-file schema-tolerant loading,
//! embedding finiteness/validity, metadata preservation, and workspace
//! module-state ingestion of real records.

use std::path::Path;

use omnimind_workspace_core::storage::HfMemoryFeeder;
use omnimind_workspace_core::types::WorkspaceConfig;
use omnimind_workspace_core::workspace::SharedWorkspace;

const HF_ROOT: &str = "/content/hf_data";

#[test]
fn discovers_parquet_files_recursively() {
    if !Path::new(HF_ROOT).is_dir() {
        eprintln!("hf_data absent — skipping");
        return;
    }
    let feeder = HfMemoryFeeder::new(Path::new(HF_ROOT));
    assert!(
        !feeder.discovered_files().is_empty(),
        "expected parquet files under {HF_ROOT}"
    );
    // Sorted deterministic discovery.
    let names: Vec<_> = feeder.discovered_files().to_vec();
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(names, sorted);
}

#[test]
fn loads_real_embeddings() {
    if !Path::new(HF_ROOT).is_dir() {
        eprintln!("hf_data absent — skipping");
        return;
    }
    let feeder = HfMemoryFeeder::new(Path::new(HF_ROOT));
    let n = feeder.len();
    assert!(n > 0, "expected ≥1 loaded vector record from {HF_ROOT}");

    let slice = feeder.next_slice(8);
    assert!(!slice.is_empty());
    for rec in &slice {
        assert!(!rec.id.is_empty());
        assert!(
            !rec.embedding.is_empty(),
            "record {} has empty embedding",
            rec.id
        );
        assert!(
            rec.embedding.iter().all(|v| v.is_finite()),
            "record {} has non-finite values",
            rec.id
        );
        // Real vectors have nonzero norm (not fabricated zeros).
        let norm: f32 = rec.embedding.iter().map(|v| v * v).sum::<f32>().sqrt();
        assert!(norm > 0.0, "record {} has zero-norm embedding", rec.id);
    }
    // Cursor advances deterministically.
    let slice2 = feeder.next_slice(8);
    assert_eq!(slice.len(), slice2.len());
    // Metadata is a faithful copy of the record payload — files whose
    // schema carries no payload column yield empty metadata (never
    // synthesized). Verify consistency: either every record has empty
    // metadata (payload-less schema) or at least one carries real keys
    // such as doc_id/source_file (acervo schema).
    let big = feeder.next_slice(64);
    let any_meta = big
        .iter()
        .chain(slice.iter())
        .chain(slice2.iter())
        .any(|r| !r.metadata.is_empty());
    if !any_meta {
        // Consistent empty metadata across the whole pool — faithful, not fabricated.
        let all_empty = big.iter().all(|r| r.metadata.is_empty());
        assert!(all_empty, "metadata inconsistency — possible fabrication");
    } else {
        let real_keys = big.iter().any(|r| {
            r.metadata.keys().any(|k| {
                [
                    "doc_id",
                    "nome_arquivo",
                    "source_file",
                    "payload",
                    "text",
                    "collection",
                ]
                .contains(&k.as_str())
            })
        });
        assert!(real_keys, "metadata present but keys look fabricated");
    }
}

#[test]
fn feeds_workspace_module_state() {
    if !Path::new(HF_ROOT).is_dir() {
        eprintln!("hf_data absent — skipping");
        return;
    }
    let feeder = HfMemoryFeeder::new(Path::new(HF_ROOT));
    let slice = feeder.next_slice(4);
    assert!(!slice.is_empty());

    let dir = tempfile::tempdir().unwrap();
    let cfg = WorkspaceConfig {
        workspace_dir: dir.path().to_path_buf(),
        phi_cache_file: dir.path().join("phi_cache.json"),
        phi_cache_sqlite: dir.path().join("phi_cache_runtime.sqlite"),
        phi_cache_audit: dir.path().join("audit.jsonl"),
        hot_memory_mirror_enabled: false,
        ..Default::default()
    };
    let ws = SharedWorkspace::new(cfg);

    for (i, rec) in slice.iter().enumerate() {
        let module = format!("hf_memory_{i}");
        let mut meta = std::collections::HashMap::new();
        meta.insert("hf_record_id".into(), serde_json::json!(rec.id));
        meta.insert(
            "hf_source_dim".into(),
            serde_json::json!(rec.embedding.len()),
        );
        ws.write_module_state(
            &module,
            &rec.embedding,
            Some(meta),
            Some("hf_memory_feeder"),
            Some(&format!("hf-gen-{i}")),
            None,
        );
    }
    assert_eq!(ws.get_all_modules().len(), slice.len());
    let emb = ws.read_module_state("hf_memory_0");
    assert_eq!(emb.len(), ws.config.embedding_dim);
    let norm: f32 = emb.iter().map(|v| v * v).sum::<f32>().sqrt();
    assert!(norm > 0.0, "stored embedding should be non-zero");

    let hist = ws.get_module_history("hf_memory_0", 8);
    assert_eq!(hist.len(), 1);
    assert_eq!(
        hist[0].metadata["hf_source_dim"].as_i64().unwrap() as usize,
        slice[0].embedding.len()
    );
}
