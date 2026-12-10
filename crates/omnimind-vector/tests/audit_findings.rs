// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Integration tests for the H1/H2/H3/M3 audit findings:
//!
//! - H1: a failed durable Parquet write never leaks uncommitted records into memory.
//! - H2: strict local-durable-first commit order (JSONL → Parquet → SQLite → memory →
//!   Qdrant) with `synced_qdrant` bookkeeping and `reconcile_unsynced_to_qdrant`.
//! - H3: append-only date-partitioned Parquet parts (`dt=YYYY-MM-DD/part-*.parquet`).
//! - M3: per-record dimension validation before the Qdrant mirror batch.

use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use omnimind_vector::{
    DualMode, DualStoreConfig, DualVectorStore, ParquetVectorStore, QdrantConfig, VectorRecord,
};
use serde_json::{json, Value};
use tempfile::tempdir;

fn rec(id: &str, vector: Vec<f32>) -> VectorRecord {
    VectorRecord::new(id, vector, json!({"tag": id}), "neuro", "test_col")
}

// ── Mock Qdrant REST endpoint ────────────────────────────────────────────────

/// Minimal HTTP/1.1 mock of the Qdrant REST API. Responds `200` with a JSON body,
/// or `500` while `failures_remaining > 0` (decremented per request). Every request
/// body is captured into `bodies` for assertions.
struct MockQdrant {
    url: String,
    bodies: Arc<Mutex<Vec<String>>>,
    failures_remaining: Arc<AtomicUsize>,
}

fn spawn_mock_qdrant() -> MockQdrant {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock qdrant");
    let port = listener.local_addr().expect("local addr").port();
    let bodies = Arc::new(Mutex::new(Vec::new()));
    let failures = Arc::new(AtomicUsize::new(0));

    let bodies_t = bodies.clone();
    let failures_t = failures.clone();
    thread::spawn(move || {
        for stream in listener.incoming() {
            match stream {
                Ok(mut s) => {
                    let bodies = bodies_t.clone();
                    let failures = failures_t.clone();
                    thread::spawn(move || handle_conn(&mut s, bodies, failures));
                }
                Err(_) => continue,
            }
        }
    });

    MockQdrant {
        url: format!("http://127.0.0.1:{port}"),
        bodies,
        failures_remaining: failures,
    }
}

fn find_subslice(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

fn handle_conn(
    stream: &mut TcpStream,
    bodies: Arc<Mutex<Vec<String>>>,
    failures: Arc<AtomicUsize>,
) {
    let mut buf: Vec<u8> = Vec::new();
    let mut tmp = [0u8; 8192];
    loop {
        // Read until complete request (headers + body) is buffered.
        let (total_len, keep_alive) = loop {
            if let Some(pos) = find_subslice(&buf, b"\r\n\r\n") {
                let head = String::from_utf8_lossy(&buf[..pos]).to_string();
                let mut content_len = 0usize;
                let mut keep_alive = true; // HTTP/1.1 default
                for line in head.split("\r\n").skip(1) {
                    if let Some((k, v)) = line.split_once(':') {
                        let key = k.trim().to_ascii_lowercase();
                        let val = v.trim();
                        if key == "content-length" {
                            content_len = val.parse().unwrap_or(0);
                        } else if key == "connection" {
                            keep_alive = !val.eq_ignore_ascii_case("close");
                        }
                    }
                }
                break (pos + 4 + content_len, keep_alive);
            }
            match stream.read(&mut tmp) {
                Ok(0) | Err(_) => return,
                Ok(n) => buf.extend_from_slice(&tmp[..n]),
            }
        };
        while buf.len() < total_len {
            match stream.read(&mut tmp) {
                Ok(0) | Err(_) => return,
                Ok(n) => buf.extend_from_slice(&tmp[..n]),
            }
        }
        let head_end = find_subslice(&buf, b"\r\n\r\n").expect("headers parsed");
        let body = String::from_utf8_lossy(&buf[head_end + 4..total_len]).to_string();
        bodies.lock().expect("bodies lock").push(body);
        buf.drain(..total_len);

        let fail = failures
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |f| {
                if f > 0 {
                    Some(f - 1)
                } else {
                    None
                }
            })
            .is_ok();
        let (status, payload) = if fail {
            (
                "500 Internal Server Error",
                "{\"result\":{\"error\":\"injected failure\"}}",
            )
        } else {
            ("200 OK", "{\"result\":{\"status\":\"ok\"}}")
        };
        let conn_hdr = if keep_alive { "keep-alive" } else { "close" };
        let resp = format!(
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: {conn_hdr}\r\n\r\n{payload}",
            payload.len()
        );
        if stream.write_all(resp.as_bytes()).is_err() {
            return;
        }
        if !keep_alive {
            return;
        }
    }
}

fn mock_bodies(mock: &MockQdrant) -> Vec<String> {
    mock.bodies.lock().expect("bodies lock").clone()
}

fn qdrant_cfg(url: &str, collection: &str) -> QdrantConfig {
    QdrantConfig::new(url, collection).with_timeout_ms(400)
}

// ── H1: commit-before-expose durability ──────────────────────────────────────

#[test]
fn h1_failed_parquet_write_never_leaks_into_memory() {
    let dir = tempdir().expect("tempdir");

    // Scenario A: the parquet parent path is blocked by a regular file, so the durable
    // write is impossible from the start (fails even when running as root).
    let blocker = dir.path().join("blocker_file");
    fs::write(&blocker, b"not a directory").expect("write blocker");
    let cfg_a = DualStoreConfig {
        collection: "h1_a".to_string(),
        mode: DualMode::ParquetOnly,
        parquet_path: blocker.join("nested").join("h1_a.parquet"),
        sqlite_path: dir.path().join("h1_a.sqlite"),
        jsonl_path: dir.path().join("h1_a.jsonl"),
        qdrant: None,
        postgres: None,
        partitioned_append_dir: None,
    };
    let mut store_a = DualVectorStore::open(cfg_a).expect("open store A");
    let phantom = vec![rec("phantom-a", vec![0.0, 0.0, 1.0])];
    assert!(
        store_a.upsert(&phantom).is_err(),
        "upsert must fail when durable parquet write is impossible"
    );
    assert_eq!(
        store_a.parquet_store().len(),
        0,
        "in-memory store must remain unchanged after failed durable write"
    );
    assert!(store_a.parquet_store().get("phantom-a").is_none());
    // WAL intent was appended (step 1) but the SQLite manifest commit (step 3) never ran.
    assert_eq!(store_a.jsonl().read_all().expect("jsonl").len(), 1);
    assert_eq!(store_a.sqlite().count_manifests("h1_a").expect("count"), 0);

    // Scenario B: previously committed records survive a later failed write.
    let cfg_b = DualStoreConfig::in_directory(dir.path(), "h1_b").with_mode(DualMode::ParquetOnly);
    let pq_path = cfg_b.parquet_path.clone();
    let mut store_b = DualVectorStore::open(cfg_b).expect("open store B");
    let committed = vec![
        rec("a1", vec![1.0, 0.0, 0.0]),
        rec("a2", vec![0.0, 1.0, 0.0]),
    ];
    store_b.upsert(&committed).expect("initial commit");
    assert_eq!(store_b.parquet_store().len(), 2);

    // Turn the parquet target into a directory so the atomic rename stage fails.
    fs::remove_file(&pq_path).expect("remove parquet file");
    fs::create_dir(&pq_path).expect("replace parquet path with dir");
    let phantom_b = vec![rec("phantom-b", vec![0.0, 0.0, 1.0])];
    assert!(store_b.upsert(&phantom_b).is_err());
    assert_eq!(store_b.parquet_store().len(), 2);
    assert!(store_b.parquet_store().get("phantom-b").is_none());
    assert!(store_b.parquet_store().get("a1").is_some());

    // Phantom records are not searchable, and no manifest was committed for them.
    let res = store_b.search(&[0.0, 0.0, 1.0], 5, None);
    assert!(res.hits.iter().all(|h| h.id != "phantom-b"));
    assert_eq!(res.telemetry_warning, None);
    assert_eq!(store_b.sqlite().count_manifests("h1_b").expect("count"), 2);
    assert_eq!(store_b.jsonl().read_all().expect("jsonl").len(), 3);
}

// ── H2: strict local-durable-first commit order + reconcile ──────────────────

#[test]
fn h2_commit_order_sync_flags_and_reconcile() {
    let dir = tempdir().expect("tempdir");
    let mock = spawn_mock_qdrant();
    // First Qdrant request fails (500), subsequent ones succeed.
    mock.failures_remaining.store(1, Ordering::SeqCst);

    let cfg = DualStoreConfig::in_directory(dir.path(), "h2_col")
        .with_mode(DualMode::ParquetPreferredDualQdrant)
        .with_qdrant(qdrant_cfg(&mock.url, "h2_col"));
    let mut dual = DualVectorStore::open(cfg).expect("open dual store");

    let records = vec![
        rec("h2-1", vec![1.0, 0.0, 0.0]),
        rec("h2-2", vec![0.0, 1.0, 0.0]),
    ];
    let report = dual.upsert(&records).expect("local upsert must succeed");
    assert_eq!(report.records_written, 2);
    assert!(report.parquet_written);
    assert!(report.parquet_path.exists());
    assert_eq!(report.jsonl_appended, 2);
    assert_eq!(report.sqlite_indexed, 2);
    assert_eq!(report.qdrant_mirrored, 0);
    assert!(report.qdrant_error.is_some());
    assert_eq!(report.skipped_dim_mismatch, 0);

    // All local layers committed; manifests pending sync (never ahead of local state).
    assert_eq!(dual.jsonl().read_all().expect("jsonl").len(), 2);
    assert_eq!(dual.parquet_store().len(), 2);
    let unsynced = dual
        .sqlite()
        .list_unsynced_manifests("h2_col", None)
        .expect("unsynced list");
    assert_eq!(unsynced.len(), 2);
    assert!(unsynced.iter().all(|m| !m.synced_qdrant));

    // Reconcile now reaches the mock and flags the manifests synced.
    let rec_report = dual.reconcile_unsynced_to_qdrant().expect("reconcile");
    assert_eq!(rec_report.unsynced_found, 2);
    assert_eq!(rec_report.synced, 2);
    assert_eq!(rec_report.remaining_unsynced, 0);
    assert_eq!(rec_report.skipped_missing, 0);
    assert_eq!(rec_report.skipped_dim_mismatch, 0);
    assert!(rec_report.qdrant_error.is_none());
    assert!(dual
        .sqlite()
        .list_unsynced_manifests("h2_col", None)
        .expect("unsynced after")
        .is_empty());

    // The mock observed exactly two upsert requests (initial attempt + reconcile),
    // each carrying both points.
    let bodies = mock_bodies(&mock);
    assert_eq!(bodies.len(), 2);
    let points = serde_json::from_str::<Value>(&bodies[1]).expect("request json");
    assert_eq!(points["points"].as_array().expect("points array").len(), 2);

    // Second reconcile is a clean no-op.
    let again = dual.reconcile_unsynced_to_qdrant().expect("reconcile noop");
    assert_eq!(again.unsynced_found, 0);
    assert_eq!(again.synced, 0);
}

#[test]
fn h2_reconcile_reports_error_when_qdrant_offline() {
    let dir = tempdir().expect("tempdir");
    let unused_port = {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral");
        listener.local_addr().expect("local addr").port()
    };
    let cfg = DualStoreConfig::in_directory(dir.path(), "h2_off")
        .with_mode(DualMode::ParquetPreferredDualQdrant)
        .with_qdrant(qdrant_cfg(
            &format!("http://127.0.0.1:{unused_port}"),
            "h2_off",
        ));
    let mut dual = DualVectorStore::open(cfg).expect("open");

    dual.upsert(&[rec("off-1", vec![1.0, 0.0])])
        .expect("upsert");
    let rep = dual.reconcile_unsynced_to_qdrant().expect("reconcile");
    assert_eq!(rep.unsynced_found, 1);
    assert_eq!(rep.synced, 0);
    assert_eq!(rep.remaining_unsynced, 1);
    assert!(rep.qdrant_error.is_some());

    // ParquetOnly: reconcile reports disabled without erroring.
    let cfg_only =
        DualStoreConfig::in_directory(dir.path(), "h2_only").with_mode(DualMode::ParquetOnly);
    let mut only = DualVectorStore::open(cfg_only).expect("open only");
    only.upsert(&[rec("o1", vec![1.0, 0.0])]).expect("upsert");
    let rep = only
        .reconcile_unsynced_to_qdrant()
        .expect("reconcile disabled");
    assert_eq!(rep.unsynced_found, 1);
    assert_eq!(rep.synced, 0);
    assert!(rep.qdrant_error.is_some());
}

// ── H3: append-only date-partitioned Parquet ─────────────────────────────────

fn part_files_under(base: &Path, collection: &str) -> Vec<std::path::PathBuf> {
    let coll_dir = base.join(collection);
    let mut out = Vec::new();
    if !coll_dir.is_dir() {
        return out;
    }
    for e in fs::read_dir(&coll_dir).expect("read collection dir") {
        let dt_dir = e.expect("entry").path();
        if !dt_dir.is_dir() {
            continue;
        }
        let name = dt_dir.file_name().and_then(|n| n.to_str()).unwrap_or("");
        assert!(
            name.starts_with("dt="),
            "partition dir must be dt=YYYY-MM-DD, got {name}"
        );
        assert_eq!(name.len(), "dt=YYYY-MM-DD".len());
        for pe in fs::read_dir(&dt_dir).expect("read dt dir") {
            let p = pe.expect("part entry").path();
            let fname = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if fname.starts_with("part-") && fname.ends_with(".parquet") {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

#[test]
fn h3_partitioned_part_write_load_roundtrip() {
    let dir = tempdir().expect("tempdir");
    let base = dir.path().join("lake");

    let r1 = rec("r1", vec![1.0, 0.0, 0.0]);
    let r2 = rec("r2", vec![0.0, 1.0, 0.0]);
    let r2_updated = VectorRecord::new(
        "r2",
        vec![0.0, 1.0, 0.0],
        json!({"tag": "r2-v2"}),
        "neuro",
        "test_col",
    );
    let r3 = rec("r3", vec![0.0, 0.0, 1.0]);

    let part1 = ParquetVectorStore::write_partitioned_part(&base, "col_a", &[r1.clone(), r2])
        .expect("part 1");
    let part2 = ParquetVectorStore::write_partitioned_part(&base, "col_a", &[r2_updated, r3])
        .expect("part 2");
    assert_ne!(part1, part2);
    // Parts from other collections live in their own tree.
    ParquetVectorStore::write_partitioned_part(&base, "col_b", &[rec("b1", vec![9.0, 9.0, 9.0])])
        .expect("part col_b");

    let parts = part_files_under(&base, "col_a");
    assert_eq!(parts.len(), 2);
    assert!(parts.iter().all(|p| p.exists()));

    // Deterministic partitioned load for one collection: later part wins on id conflicts.
    let mut store = ParquetVectorStore::new();
    let stats = store
        .load_partitioned_dir(&base, Some("col_a"), None)
        .expect("load partitioned");
    assert_eq!(stats.files_loaded, 2);
    assert_eq!(stats.records_loaded, 4); // 4 rows read across parts
    assert_eq!(store.len(), 3); // r2 deduplicated by id, later part wins
    assert_eq!(store.get("r2").expect("r2").payload["tag"], "r2-v2");
    assert_eq!(stats.dims_seen, vec![3]);

    // collection=None loads every collection tree; max_rows caps total records.
    let mut all = ParquetVectorStore::new();
    let stats_all = all
        .load_partitioned_dir(&base, None, None)
        .expect("load all partitions");
    assert_eq!(stats_all.records_loaded, 5); // 4 col_a rows + 1 col_b row
    assert_eq!(all.len(), 4);
    let mut capped = ParquetVectorStore::new();
    let stats_cap = capped
        .load_partitioned_dir(&base, Some("col_a"), Some(2))
        .expect("load capped");
    assert_eq!(stats_cap.records_loaded, 2);
    assert_eq!(capped.len(), 2);

    // Missing directories yield empty stats rather than errors.
    let mut empty = ParquetVectorStore::new();
    let stats_empty = empty
        .load_partitioned_dir(&base, Some("nonexistent"), None)
        .expect("missing collection");
    assert_eq!(stats_empty.records_loaded, 0);
}

#[test]
fn h3_dual_store_partitioned_append_mode() {
    let dir = tempdir().expect("tempdir");
    let parts_root = dir.path().join("parts");
    let cfg = DualStoreConfig::in_directory(dir.path(), "pcol")
        .with_mode(DualMode::ParquetOnly)
        .with_partitioned_append_dir(&parts_root);
    let snapshot_path = cfg.parquet_path.clone();

    let mut dual = DualVectorStore::open(cfg.clone()).expect("open");
    let rep1 = dual.upsert(&[rec("p1", vec![1.0, 0.0])]).expect("upsert 1");
    assert!(rep1.parquet_written);
    assert!(rep1.parquet_path.to_string_lossy().contains("dt="));
    let rep2 = dual.upsert(&[rec("p2", vec![0.0, 1.0])]).expect("upsert 2");
    assert!(rep2.parquet_written);

    // Append-only parts were written; the legacy snapshot file was NOT created.
    assert_eq!(part_files_under(&parts_root, "pcol").len(), 2);
    assert!(!snapshot_path.exists());

    // Manifest parquet_path points at the committed part file.
    let manifests = dual
        .sqlite()
        .list_unsynced_manifests("pcol", None)
        .expect("manifests");
    assert_eq!(manifests.len(), 2);
    assert!(manifests.iter().all(|m| m
        .parquet_path
        .as_deref()
        .map(|p| p.contains("dt=") && p.contains("part-"))
        .unwrap_or(false)));

    // Reopening loads the partitioned parts back into memory.
    let reopened = DualVectorStore::open(cfg).expect("reopen");
    assert_eq!(reopened.parquet_store().len(), 2);
    assert!(reopened.parquet_store().get("p1").is_some());
    assert!(reopened.parquet_store().get("p2").is_some());
}

// ── M3: per-record dimension validation before Qdrant mirror ─────────────────

#[test]
fn m3_mixed_dim_batch_mirrors_only_matching_records() {
    let dir = tempdir().expect("tempdir");
    let mock = spawn_mock_qdrant();

    let cfg = DualStoreConfig::in_directory(dir.path(), "m3_col")
        .with_mode(DualMode::ParquetPreferredDualQdrant)
        .with_qdrant(qdrant_cfg(&mock.url, "m3_col"));
    let mut dual = DualVectorStore::open(cfg).expect("open");

    // Fresh collection: first record establishes the collection dim (4).
    let records = vec![
        rec("dim4", vec![0.1, 0.2, 0.3, 0.4]),
        rec("dim8", vec![0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8]),
    ];
    let report = dual.upsert(&records).expect("upsert mixed dims");
    assert_eq!(report.records_written, 2);
    assert_eq!(report.skipped_dim_mismatch, 1);
    assert_eq!(report.skipped_dim_mismatch_ids, vec!["dim8".to_string()]);
    assert_eq!(report.qdrant_mirrored, 1);
    assert!(report.qdrant_error.is_none());

    // Only the matching-dim record was sent to Qdrant.
    let bodies = mock_bodies(&mock);
    assert_eq!(bodies.len(), 1);
    let payload: Value = serde_json::from_str(&bodies[0]).expect("parse body");
    let points = payload["points"].as_array().expect("points");
    assert_eq!(points.len(), 1);
    assert_eq!(points[0]["vector"].as_array().expect("vector").len(), 4);

    // The mirrored record is flagged synced; the skipped one remains pending.
    let unsynced = dual
        .sqlite()
        .list_unsynced_manifests("m3_col", None)
        .expect("unsynced");
    assert_eq!(unsynced.len(), 1);
    assert_eq!(unsynced[0].id, "dim8");

    // Reconcile keeps skipping the mismatched manifest without failing.
    let rep = dual.reconcile_unsynced_to_qdrant().expect("reconcile");
    assert_eq!(rep.unsynced_found, 1);
    assert_eq!(rep.skipped_dim_mismatch, 1);
    assert_eq!(rep.synced, 0);
    assert_eq!(rep.remaining_unsynced, 1);
    assert!(rep.qdrant_error.is_none());
}
