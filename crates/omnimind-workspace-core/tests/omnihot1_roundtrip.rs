// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! OMNIHOT1 wire-format round-trip tests.
//! Frames produced here MUST parse via `omnimind_shm::parse_omnihot1_slice`
//! and frames produced here MUST decode back identically.

use std::collections::HashMap;

use omnimind_workspace_core::hot_memory::{
    build_hot_snapshot, decode_omnihot1, encode_omnihot1, HotMemory, HotSnapshot,
};
use omnimind_workspace_core::types::{CrossPredictionMetrics, ModuleState, WorkspaceConfig};

fn sample_snapshot() -> HotSnapshot {
    let mut modules = HashMap::new();
    modules.insert("mod_a".to_string(), vec![0.5f32, -0.25, 1.0, 0.125]);
    modules.insert("mod_b".to_string(), vec![1.5f32; 4]);

    let mut meta = HashMap::new();
    let mut m = HashMap::new();
    m.insert("kind".to_string(), serde_json::json!("test"));
    meta.insert("mod_a".to_string(), m);

    let mut writer = HashMap::new();
    writer.insert(
        "mod_a".to_string(),
        omnimind_workspace_core::hot_memory::WriterMeta {
            ttl_s: 900.0,
            written_at: 1_700_000_000.0,
            producer: "test".into(),
            generation: Some("gen-1".into()),
        },
    );

    let mut history = HashMap::new();
    history.insert(
        "mod_a".to_string(),
        vec![ModuleState {
            module_name: "mod_a".into(),
            embedding: vec![0.5f32, -0.25, 1.0, 0.125],
            timestamp: 1_700_000_000.0,
            cycle: 7,
            metadata: HashMap::new(),
        }],
    );

    let preds = vec![CrossPredictionMetrics {
        source_module: "mod_a".into(),
        target_module: "mod_b".into(),
        r_squared: 0.9,
        correlation: 0.95,
        mutual_information: 0.8,
        granger_causality: 0.4,
        transfer_entropy: 0.3,
        score: 0.0,
        timestamp: 1_700_000_001.0,
    }];

    let cfg = WorkspaceConfig::default();
    build_hot_snapshot(
        &cfg,
        42,
        "test_producer",
        Some("gen-7".into()),
        &modules,
        &meta,
        &writer,
        &history,
        &preds,
        64,
        128,
    )
}

#[test]
fn encode_decode_roundtrip() {
    let snap = sample_snapshot();
    let frame = encode_omnihot1(&snap).expect("encode");
    assert_eq!(&frame[0..8], b"OMNIHOT1");
    let (header, decoded) = decode_omnihot1(&frame).expect("decode");
    assert_eq!(header["encoding"], "gzip+json");
    assert_eq!(decoded.cycle, 42);
    assert_eq!(decoded.producer, "test_producer");
    assert_eq!(decoded.modules.len(), 2);
    assert_eq!(decoded.modules["mod_a"], vec![0.5f32, -0.25, 1.0, 0.125]);
    assert_eq!(decoded.recent_cross_predictions.len(), 1);
    assert_eq!(decoded.history_tail["mod_a"].len(), 1);
}

#[test]
fn shm_parser_accepts_our_frame() {
    let snap = sample_snapshot();
    let frame = encode_omnihot1(&snap).expect("encode");
    let parsed = omnimind_shm::parse_omnihot1_slice(&frame).expect("shm parse");
    assert_eq!(parsed.header.magic.as_deref(), Some("OMNIHOT1"));
    assert_eq!(parsed.header.cycle, Some(42));
    assert_eq!(parsed.header.module_count, Some(2));
    assert_eq!(
        parsed.payload_json["modules"]["mod_a"][0].as_f64().unwrap(),
        0.5
    );
    assert_eq!(parsed.payload_json["producer"], "test_producer");
}

#[test]
fn corrupted_payload_fails_sha() {
    let snap = sample_snapshot();
    let mut frame = encode_omnihot1(&snap).expect("encode");
    let last = frame.len() - 1;
    frame[last] ^= 0xFF;
    assert!(omnimind_shm::parse_omnihot1_slice(&frame).is_err());
    assert!(decode_omnihot1(&frame).is_err());
}

#[test]
fn hot_memory_channel_publish_read() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut cfg = WorkspaceConfig {
        workspace_dir: dir.path().to_path_buf(),
        hot_memory_channel_path: dir.path().join("channel.bin"),
        hot_memory_offset: 64,
        hot_memory_max_bytes: 1 << 20,
        hot_memory_mirror_enabled: true,
        ..Default::default()
    };
    cfg.embedding_dim = 4;
    let mem = HotMemory::new(cfg);
    let snap = sample_snapshot();
    let written = mem.publish(&snap).expect("publish");
    assert!(written > 0);

    let (_hdr, read_back) = mem.read().expect("read").expect("snapshot present");
    assert_eq!(read_back.cycle, 42);
    assert_eq!(read_back.modules["mod_a"], vec![0.5f32, -0.25, 1.0, 0.125]);

    // TTL pruning on the snapshot.
    let mut snap2 = read_back.clone();
    let removed = mem.prune_expired(&mut snap2, 1_700_000_000.0 + 901.0);
    assert_eq!(removed, 1);
    assert!(!snap2.modules.contains_key("mod_a"));
    assert!(snap2.modules.contains_key("mod_b"));

    // Disabled mirror → publish counted, no file touch.
    let mut cfg2 = mem.cfg.clone();
    cfg2.hot_memory_mirror_enabled = false;
    cfg2.hot_memory_channel_path = dir.path().join("never.bin");
    let mem2 = HotMemory::new(cfg2);
    assert_eq!(mem2.publish(&snap).unwrap(), 0);
    assert!(mem2.read().unwrap().is_none());
}
