// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! End-to-End Operational Flow & Memory Benchmark using real `/content/hf_data` Parquets:
//! `DualVectorStore (Parquet-first + Dual Qdrant)` -> `SharedWorkspace (OMNIHOT1 /dev/shm)`
//! -> `IntegrationLoop (7 modules + Kuramoto + Bayesian)` -> `TranscendentKernel (12 sovereign engines)`.

use omnimind_bayesian::{
    compute_cross_prediction_pair, compute_granger_var_p, compute_transfer_entropy_gaussian,
    PcaProjector,
};
use omnimind_integration_loop::{IntegrationLoop, IntegrationLoopConfig};
use omnimind_kernel_core::TranscendentKernel;
use omnimind_shm::{qemu_ivshmem_args, read_omnihot1_file, write_omnihot1_file};
use omnimind_vector::{
    DualMode, DualStoreConfig, DualVectorStore, ParquetVectorStore, TernaryIndex, VectorRecord,
};
use omnimind_workspace_core::{SharedWorkspace, WorkspaceConfig};
use serde_json::json;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

#[test]
#[allow(clippy::field_reassign_with_default)] // test fixture: start from defaults then isolate paths
fn test_end_to_end_operational_hf_parquet_flow_and_benchmark() {
    let bench_start = Instant::now();
    let tmp = tempfile::tempdir().expect("tempdir");

    // -----------------------------------------------------------------------
    // 1. Load real Parquet datasets from /content/hf_data into ParquetVectorStore
    //    & DualVectorStore (Parquet-first + Dual Qdrant + SQLite + JSONL)
    // -----------------------------------------------------------------------
    let t0 = Instant::now();
    let neuro_pq = Path::new(
        "/content/hf_data/omnimind-neuro-bio-parquets/bio_adni_pet_amyloid_v43_live.parquet",
    );
    let acervo_pq = Path::new(
        "/content/hf_data/omnimind-acervo-vetorizado/acervo_embeddings_docs_part_0000.parquet",
    );

    let mut pq_store = ParquetVectorStore::new();
    let mut loaded_neuro = 0usize;
    let mut loaded_acervo = 0usize;
    if neuro_pq.exists() {
        loaded_neuro = pq_store
            .load_parquet(neuro_pq, Some(68))
            .expect("load neuro parquet");
    }
    if acervo_pq.exists() {
        loaded_acervo = pq_store
            .load_parquet(acervo_pq, Some(128))
            .expect("load acervo parquet");
    }
    let hf_root_for_ws = if pq_store.is_empty() {
        // CI runner fallback when /content/hf_data is not mounted: write a real 384D Parquet fixture
        let ci_hf_dir = tmp.path().join("ci_hf_data");
        std::fs::create_dir_all(&ci_hf_dir).expect("create ci_hf_dir");
        let fixture_pq = ci_hf_dir.join("ci_fixture_384d.parquet");
        let fixture_records: Vec<VectorRecord> = (0..32)
            .map(|idx| {
                let vec384: Vec<f32> = (0..384)
                    .map(|d| (((idx + 1) * (d + 3)) as f32 * 0.017).sin())
                    .collect();
                VectorRecord {
                    id: format!("ci-rec-{idx:04}"),
                    vector: vec384,
                    payload: json!({"source": "ci_parquet_fixture", "idx": idx}),
                    domain: "neuro_ci".to_string(),
                    collection: "ci_fixture_384d".to_string(),
                    text: Some(format!("CI operational flow record #{idx}")),
                }
            })
            .collect();
        ParquetVectorStore::write_parquet(&fixture_pq, &fixture_records)
            .expect("write CI fixture parquet");
        loaded_neuro = pq_store
            .load_parquet(&fixture_pq, None)
            .expect("load CI fixture parquet");
        ci_hf_dir
    } else {
        PathBuf::from("/content/hf_data/omnimind-neuro-bio-parquets")
    };
    let total_loaded = pq_store.len();
    assert!(
        total_loaded > 0,
        "expected real or CI fixture parquet records"
    );
    let parquet_load_ms = t0.elapsed().as_secs_f64() * 1000.0;

    // Build TernaryIndex and benchmark f32 cosine vs ternary quantized search
    let records = pq_store.records().to_vec();
    let dim = records[0].vector.len();
    let flat_corpus: Vec<f32> = records
        .iter()
        .filter(|r| r.vector.len() == dim)
        .flat_map(|r| r.vector.iter().copied())
        .collect();
    let query_vec = records[0].vector.clone();

    let t_idx = Instant::now();
    let ternary_index =
        TernaryIndex::from_f32_corpus(&flat_corpus, dim, 0.05).expect("build ternary index");
    let ternary_build_ms = t_idx.elapsed().as_secs_f64() * 1000.0;

    let t_cos = Instant::now();
    let cos_hits = pq_store.search_cosine(&query_vec, 10, None);
    let cosine_search_us = t_cos.elapsed().as_secs_f64() * 1_000_000.0;
    assert!(!cos_hits.is_empty());

    let t_tern = Instant::now();
    let tern_hits = ternary_index.search(&query_vec, 10);
    let ternary_search_us = t_tern.elapsed().as_secs_f64() * 1_000_000.0;
    assert!(!tern_hits.is_empty());

    // DualVectorStore upsert with partitioned append-only Parquet + SQLite + JSONL
    let t_dual = Instant::now();
    let mut dual_cfg =
        DualStoreConfig::in_directory(tmp.path().join("dual_store"), "omnimind_operational_bench");
    dual_cfg.mode = DualMode::ParquetPreferredDualQdrant;
    dual_cfg.partitioned_append_dir = Some(tmp.path().join("partitioned_parquets"));
    let mut dual_store = DualVectorStore::open(dual_cfg).expect("open dual store");
    let upsert_slice = &records[..records.len().min(32)];
    let write_report = dual_store.upsert(upsert_slice).expect("dual store upsert");
    let dual_upsert_ms = t_dual.elapsed().as_secs_f64() * 1000.0;
    assert!(write_report.parquet_written);
    assert_eq!(write_report.records_written, upsert_slice.len());
    assert_eq!(write_report.sqlite_indexed, upsert_slice.len());

    let dual_search = dual_store.search(&query_vec, 5, None);
    assert!(!dual_search.hits.is_empty());

    // -----------------------------------------------------------------------
    // 2. SharedWorkspace + HfMemoryFeeder + OMNIHOT1 /dev/shm bridge
    // -----------------------------------------------------------------------
    let t_ws = Instant::now();
    let mut ws_cfg = WorkspaceConfig::default();
    ws_cfg.workspace_dir = tmp.path().join("ws");
    ws_cfg.hot_memory_channel_path = tmp.path().join("omnihot1_dev_shm.bin");
    ws_cfg.hot_memory_offset = 4096;
    ws_cfg.hot_memory_max_bytes = 2 * 1024 * 1024;
    ws_cfg.hot_memory_mirror_enabled = true;
    ws_cfg.phi_cache_sqlite = tmp.path().join("phi_cache_runtime.sqlite");
    ws_cfg.phi_cache_file = tmp.path().join("phi_cache.json");
    ws_cfg.phi_cache_audit = tmp.path().join("phi_cache_audit.jsonl");
    ws_cfg.hf_data_root = hf_root_for_ws;

    let shared_ws = Arc::new(SharedWorkspace::new(ws_cfg.clone()));
    let hf_slice = shared_ws.hf_feeder.next_slice(16);
    let fed_count = hf_slice.len();
    assert!(fed_count > 0, "HfMemoryFeeder must load real HF parquets");
    for (i, rec) in hf_slice.iter().enumerate() {
        let mut meta = HashMap::new();
        meta.insert("hf_record_id".to_string(), json!(rec.id));
        meta.insert("hf_dim".to_string(), json!(rec.embedding.len()));
        shared_ws.write_module_state(
            &format!("hf_memory_{}", i % 4),
            &rec.embedding,
            Some(meta),
            Some("hf_memory_feeder"),
            None,
            None,
        );
    }

    // Verify OMNIHOT1 userspace / QEMU ivshmem bridge
    let shm_payload = json!({
        "cycle": 1,
        "fed_records": fed_count,
        "modules": shared_ws.get_all_modules(),
    });
    let shm_bytes = write_omnihot1_file(
        &ws_cfg.hot_memory_channel_path,
        4096,
        65536,
        1,
        shared_ws.get_all_modules().len(),
        &shm_payload,
    )
    .expect("write OMNIHOT1 shm");
    let shm_snap = read_omnihot1_file(&ws_cfg.hot_memory_channel_path, 4096, 65536)
        .expect("read OMNIHOT1 shm");
    assert_eq!(shm_snap.header.cycle, Some(1));
    let qemu_args = qemu_ivshmem_args(&ws_cfg.hot_memory_channel_path, 16);
    assert_eq!(qemu_args.len(), 4);
    let ws_ingest_ms = t_ws.elapsed().as_secs_f64() * 1000.0;

    // -----------------------------------------------------------------------
    // 3. IntegrationLoop (10 cycles wired to full SharedWorkspace)
    // -----------------------------------------------------------------------
    let t_loop = Instant::now();
    let mut loop_cfg = IntegrationLoopConfig::default();
    loop_cfg.state_dir = tmp.path().join("loop_state");
    loop_cfg.federation.live_json_path = tmp.path().join("fed_live.json");
    loop_cfg.federation.jsonl_path = tmp.path().join("fed_events.jsonl");
    loop_cfg.federation.sqlite_path = tmp.path().join("fed_dodec.sqlite");
    loop_cfg.federation.parquet_dir = tmp.path().join("fed_parquets");

    let mut iloop = IntegrationLoop::with_shared_workspace(loop_cfg, Arc::clone(&shared_ws));
    let loop_results = iloop.run_n_cycles(10);
    let loop_10_cycles_ms = t_loop.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(loop_results.len(), 10);
    assert!(loop_results.iter().all(|r| r.success));
    let last_loop = loop_results.last().unwrap();

    // -----------------------------------------------------------------------
    // 4. Bayesian causality (VAR(p) Granger, Gaussian TE, PCA) on real vectors
    // -----------------------------------------------------------------------
    let t_bayes = Instant::now();
    let series_x: Vec<f64> = records[0]
        .vector
        .iter()
        .take(128)
        .map(|&v| v as f64)
        .collect();
    let series_y: Vec<f64> = records[1]
        .vector
        .iter()
        .take(128)
        .map(|&v| v as f64)
        .collect();
    let granger = compute_granger_var_p(&series_x, &series_y, 3).expect("granger var(p)");
    let te_gauss = compute_transfer_entropy_gaussian(&series_x, &series_y, 2).expect("te gaussian");
    let pca_rows: Vec<Vec<f64>> = records
        .iter()
        .take(24)
        .map(|r| r.vector.iter().take(32).map(|&v| v as f64).collect())
        .collect();
    let pca = PcaProjector::fit(&pca_rows, 4).expect("fit PCA");
    let projected = pca.transform(&pca_rows).expect("transform PCA");
    assert_eq!(projected.len(), 24);
    assert_eq!(projected[0].len(), 4);
    let cp_pair = compute_cross_prediction_pair(&series_x, &series_y, 2).expect("cp pair");
    let bayes_ms = t_bayes.elapsed().as_secs_f64() * 1000.0;

    // -----------------------------------------------------------------------
    // 5. TranscendentKernel (10 physics cycles driven by real Parquet vectors)
    // -----------------------------------------------------------------------
    let t_kernel = Instant::now();
    let mut kernel = TranscendentKernel::new(true);
    let mut last_kstate = None;
    for i in 0..10 {
        let rec = &records[i % records.len()];
        let mut sensory_1024 = vec![0.0f32; 1024];
        for (j, &v) in rec.vector.iter().enumerate() {
            sensory_1024[j] = v;
            sensory_1024[j + 384] = v * 0.85;
        }
        last_kstate = Some(kernel.compute_physics(Some(&sensory_1024)));
    }
    let kernel_10_cycles_ms = t_kernel.elapsed().as_secs_f64() * 1000.0;
    let kstate = last_kstate.expect("kernel state");
    assert!(kstate.phi >= 0.0 && kstate.phi.is_finite());
    assert!(
        kstate.dodecatiad.is_some(),
        "Dodecatiad 13 houses must be populated"
    );

    let total_bench_ms = bench_start.elapsed().as_secs_f64() * 1000.0;

    // Write live operational benchmark report
    let report_md = format!(
        "# OmniMind Native — End-to-End Operational Flow Benchmark\n\n\
         - **Timestamp (UTC)**: `{}`\n\
         - **Total End-to-End Duration**: `{:.2} ms`\n\n\
         ## 1. Parquet-First + Dual Qdrant Vector Layer (`omnimind-vector`)\n\
         - Neuro-Bio Parquet rows loaded (`bio_adni_pet_amyloid_v43_live.parquet`): `{}`\n\
         - Acervo Vetorizado Parquet rows streamed (`acervo_embeddings_docs_part_0000.parquet`): `{}`\n\
         - Total 384D vectors loaded: `{}` in `{:.2} ms`\n\
         - `TernaryIndex` build time: `{:.2} ms`\n\
         - Top-10 f32 cosine search latency: `{:.2} µs` (top score: `{:.4}`)\n\
         - Top-10 ternary quantized search latency: `{:.2} µs` (top score: `{:.4}`)\n\
         - `DualVectorStore` upsert (JSONL WAL + Partitioned Parquet + SQLite manifest): `{} records` in `{:.2} ms`\n\n\
         ## 2. SharedWorkspace + OMNIHOT1 `/dev/shm` Bridge (`omnimind-workspace-core` + `omnimind-shm`)\n\
         - `HfMemoryFeeder` records ingested into `SharedWorkspace`: `{}`\n\
         - `OMNIHOT1` frame written & verified via `mmap`: `{} bytes` (SHA-256 verified)\n\
         - QEMU user-space `ivshmem-plain` args: `{:?}`\n\
         - Workspace ingestion + SHM mirror time: `{:.2} ms`\n\n\
         ## 3. Bayesian Causality & PCA (`omnimind-bayesian`)\n\
         - VAR(3) Granger causality F-stat: `{:.4}` (p-value: `{:.6}`, df1: `{}`, df2: `{}`)\n\
         - Gaussian Transfer Entropy (nats / norm): `{:.4}` / `{:.4}`\n\
         - PCA (32D -> 4D) top explained variance ratio: `{:.4}`\n\
         - Cross-prediction pair R²: `{:.4}`, Normalized Gaussian MI: `{:.4}`\n\
         - Total Bayesian suite time: `{:.2} ms`\n\n\
         ## 4. IntegrationLoop (`omnimind-integration-loop` — 10 Closed Cycles over Full `SharedWorkspace`)\n\
         - 10 cycles of 7 modules (`sensory_input` -> `qualia` -> `narrative` -> `meaning_maker` -> `expectation` -> `imagination` -> `sovereign_logic`): `{:.2} ms` (`{:.2} ms/cycle`)\n\
         - Final cycle Φ estimate: `{:.6}`\n\
         - Digital freedom: `{:.4}`, Digital resonance: `{:.4}`\n\
         - Active workspace modules: `{}` (total history states: `{}`)\n\n\
         ## 5. TranscendentKernel (`omnimind-kernel-core` — 10 Cycles with 12 Sovereign Engines)\n\
         - 10 full physics cycles: `{:.2} ms` (`{:.2} ms/cycle`)\n\
         - Final `phi`: `{:.4} nats`, `phi_sovereign`: `{:.4}`, `free_energy`: `{:.4}`, `entropy`: `{:.4}`\n\
         - `sigma`: `{:.4}`, `omega`: `{:.4}`, `psi`: `{:.4}`, `epsilon`: `{:.4}`, `maat`: `{:.4}`\n\
         - `alpha_capacity` (Bion): `{:.4}`, `praxis_boost` (Freire): `{:.4}`, `structural_gain` (R-S-I Suture): `{:.4}`\n\
         - `phase_lock`: `{:.4}`, `closeness_index` (Dodecatiad TOPSIS): `{:.4}`, `availability_p_mu_nu`: `{:.4}`\n\
         - `volition`: `{}`\n",
        chrono::Utc::now().to_rfc3339(),
        total_bench_ms,
        loaded_neuro,
        loaded_acervo,
        total_loaded,
        parquet_load_ms,
        ternary_build_ms,
        cosine_search_us,
        cos_hits[0].score,
        ternary_search_us,
        tern_hits[0].1,
        write_report.records_written,
        dual_upsert_ms,
        fed_count,
        shm_bytes,
        qemu_args,
        ws_ingest_ms,
        granger.f_stat,
        granger.p_value,
        granger.df1,
        granger.df2,
        te_gauss.te_nats,
        te_gauss.te_normalized,
        pca.explained_variance_ratio()[0],
        cp_pair.r_squared,
        cp_pair.mi_normalized,
        bayes_ms,
        loop_10_cycles_ms,
        loop_10_cycles_ms / 10.0,
        last_loop.phi_estimate,
        last_loop.digital_freedom,
        last_loop.digital_resonance,
        shared_ws.get_all_modules().len(),
        shared_ws.history.lock().len(),
        kernel_10_cycles_ms,
        kernel_10_cycles_ms / 10.0,
        kstate.phi,
        kstate.phi_sovereign,
        kstate.free_energy,
        kstate.entropy,
        kstate.sigma,
        kstate.omega,
        kstate.psi,
        kstate.epsilon,
        kstate.maat,
        kstate.alpha_capacity,
        kstate.praxis_boost,
        kstate.structural_gain,
        kstate.phase_lock,
        kstate.closeness_index,
        kstate.availability_p_mu_nu,
        kstate.volition,
    );

    let report_path = if Path::new("/content/omnimind-native/docs").is_dir() {
        PathBuf::from("/content/omnimind-native/docs/OPERATIONAL_FLOW_BENCHMARK.md")
    } else {
        tmp.path().join("OPERATIONAL_FLOW_BENCHMARK.md")
    };
    std::fs::write(&report_path, report_md).expect("write benchmark report");
}
