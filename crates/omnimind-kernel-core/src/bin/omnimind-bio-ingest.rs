// SPDX-License-Identifier: Apache-2.0
//! Pure-Rust Parquet cross-domain bio ingestion and Q19 / Mesh-464D projection CLI.

use std::collections::BTreeSet;
use std::env;
use std::fs::File;
use std::path::{Path, PathBuf};

use arrow::array::{Array, Float32Array, Float64Array, Int32Array, Int64Array};
use arrow::datatypes::DataType;
use omnimind_kernel_core::crossdomain_ingest::{
    ingest_knowledge_domain, KnowledgeDomainKind, KnowledgeDomainSignal,
};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use serde::Serialize;

#[derive(Serialize)]
struct BioIngestReport {
    input_dir: String,
    files_processed: usize,
    total_rows_projected: usize,
    q19_l1_norm_mean: f64,
    q19_pairwise_l1_min: f64,
    q19_max_distinct_count: usize,
    mesh_freud_mean: f64,
    mesh_dolto_mean: f64,
    mesh_klein_mean: f64,
    mesh_conflict_mean: f64,
}

fn collect_parquet_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for ent in rd.flatten() {
            let p = ent.path();
            if p.extension().and_then(|e| e.to_str()) == Some("parquet") {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

fn extract_row_observables(batch: &arrow::record_batch::RecordBatch, row: usize) -> Vec<f64> {
    let mut obs = Vec::new();
    for (col_idx, field) in batch.schema().fields().iter().enumerate() {
        let arr = batch.column(col_idx);
        if arr.is_null(row) {
            continue;
        }
        let val = match field.data_type() {
            DataType::Float64 => arr
                .as_any()
                .downcast_ref::<Float64Array>()
                .map(|a| a.value(row)),
            DataType::Float32 => arr
                .as_any()
                .downcast_ref::<Float32Array>()
                .map(|a| f64::from(a.value(row))),
            DataType::Int64 => arr
                .as_any()
                .downcast_ref::<Int64Array>()
                .map(|a| a.value(row) as f64),
            DataType::Int32 => arr
                .as_any()
                .downcast_ref::<Int32Array>()
                .map(|a| f64::from(a.value(row))),
            _ => None,
        };
        if let Some(v) = val {
            if v.is_finite() {
                obs.push(v.abs());
            }
        }
    }
    obs
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir_arg = env::args()
        .nth(1)
        .unwrap_or_else(|| "/content/bio_data/encode-chip-seq-vetorizado/parquet".to_string());
    let max_rows: usize = env::args()
        .nth(2)
        .and_then(|s| s.parse().ok())
        .unwrap_or(500);

    let files = collect_parquet_files(Path::new(&dir_arg));
    let mut q19_vecs: Vec<[f64; 19]> = Vec::new();
    let mut max_q19_keys: BTreeSet<u64> = BTreeSet::new();
    let (mut l1_sum, mut freud_sum, mut dolto_sum, mut klein_sum, mut conflict_sum) =
        (0.0, 0.0, 0.0, 0.0, 0.0);

    for path in &files {
        let file = File::open(path)?;
        let builder = ParquetRecordBatchReaderBuilder::try_new(file)?;
        let reader = builder.with_batch_size(256).build()?;
        for batch_res in reader {
            let batch = batch_res?;
            for row in 0..batch.num_rows() {
                if q19_vecs.len() >= max_rows {
                    break;
                }
                let obs = extract_row_observables(&batch, row);
                if obs.is_empty() {
                    continue;
                }
                let sig = KnowledgeDomainSignal {
                    domain: KnowledgeDomainKind::BiologicalCellular,
                    observables: obs,
                    novelty: 0.5,
                    coherence: 0.5,
                    contradiction_density: 0.5,
                    processing_cost: 0.1,
                };
                let coupling = ingest_knowledge_domain(&sig);
                let q19 = coupling.projection.q19;
                let l1: f64 = q19.iter().map(|x| x.abs()).sum();
                let max_val = q19.iter().copied().fold(0.0f64, f64::max);
                max_q19_keys.insert((max_val * 1e9).round() as u64);
                l1_sum += l1;
                freud_sum += coupling.mesh_464.freud;
                dolto_sum += coupling.mesh_464.dolto;
                klein_sum += coupling.mesh_464.klein;
                conflict_sum += coupling.mesh_464.reg_conflict;
                q19_vecs.push(q19);
            }
            if q19_vecs.len() >= max_rows {
                break;
            }
        }
    }

    let mut pairwise_min = f64::INFINITY;
    for i in 0..q19_vecs.len() {
        for j in (i + 1)..q19_vecs.len() {
            let d: f64 = q19_vecs[i]
                .iter()
                .zip(q19_vecs[j].iter())
                .map(|(a, b)| (a - b).abs())
                .sum();
            if d > 1e-12 && d < pairwise_min {
                pairwise_min = d;
            }
        }
    }
    if !pairwise_min.is_finite() {
        pairwise_min = 0.0;
    }

    let n = q19_vecs.len().max(1) as f64;
    let report = BioIngestReport {
        input_dir: dir_arg,
        files_processed: files.len(),
        total_rows_projected: q19_vecs.len(),
        q19_l1_norm_mean: l1_sum / n,
        q19_pairwise_l1_min: pairwise_min,
        q19_max_distinct_count: max_q19_keys.len(),
        mesh_freud_mean: freud_sum / n,
        mesh_dolto_mean: dolto_sum / n,
        mesh_klein_mean: klein_sum / n,
        mesh_conflict_mean: conflict_sum / n,
    };
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
