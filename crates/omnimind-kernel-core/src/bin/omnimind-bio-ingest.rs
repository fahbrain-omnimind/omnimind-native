// SPDX-License-Identifier: Apache-2.0
//! Pure-Rust multi-domain bio ingestion & analysis CLI (Parquet, ENCODE T1, Hi-C text/HDF5, MassSpecGym, GTEx+GENCODE).

use std::collections::BTreeSet;
use std::env;
use std::fs::File;
use std::path::{Path, PathBuf};

use omnimind_kernel_core::bio_datasets::{
    extract_row_observables, run_encode_t1, run_gtex_gencode, run_hic_ecoli, run_hic_hdf5,
    run_massspec_tsv,
};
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

fn run_parquet_dir(dir_arg: String, max_rows: usize) -> Result<(), Box<dyn std::error::Error>> {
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

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bio_root = omnimind_daemon_core::paths::bio_data_root();
    let arg1 = env::args()
        .nth(1)
        .unwrap_or_else(|| bio_root.join("encode-chip-seq-vetorizado/parquet").display().to_string());
    match arg1.as_str() {
        "encode-t1" => {
            let dir = env::args()
                .nth(2)
                .unwrap_or_else(|| bio_root.join("encode-chip-seq-vetorizado").display().to_string());
            let max_rows: usize = env::args().nth(3).and_then(|s| s.parse().ok()).unwrap_or(500);
            println!("{}", serde_json::to_string_pretty(&run_encode_t1(Path::new(&dir), max_rows)?)?);
        }
        "hic-ecoli" => {
            let dir = env::args()
                .nth(2)
                .unwrap_or_else(|| bio_root.join("omnimind-hic-multispecies/ecoli").display().to_string());
            println!("{}", serde_json::to_string_pretty(&run_hic_ecoli(Path::new(&dir))?)?);
        }
        "hic-hdf5" => {
            let target = env::args()
                .nth(2)
                .unwrap_or_else(|| bio_root.join("omnimind-hic-multispecies").display().to_string());
            let bins: usize = env::args().nth(3).and_then(|s| s.parse().ok()).unwrap_or(128);
            println!("{}", serde_json::to_string_pretty(&run_hic_hdf5(Path::new(&target), bins)?)?);
        }
        "massspec" => {
            let path = env::args()
                .nth(2)
                .unwrap_or_else(|| bio_root.join("public_bio/massspecgym/data/MassSpecGym.tsv").display().to_string());
            let max_rows: usize = env::args().nth(3).and_then(|s| s.parse().ok()).unwrap_or(2000);
            println!("{}", serde_json::to_string_pretty(&run_massspec_tsv(Path::new(&path), max_rows)?)?);
        }
        "gtex-gencode" => {
            let gtex = env::args()
                .nth(2)
                .unwrap_or_else(|| bio_root.join("public_bio/GTEx_v8_gene_median_tpm.gct.gz").display().to_string());
            let gencode = env::args()
                .nth(3)
                .unwrap_or_else(|| bio_root.join("public_bio/gencode.v47.basic.annotation.gtf.gz").display().to_string());
            let max_genes: usize = env::args().nth(4).and_then(|s| s.parse().ok()).unwrap_or(5000);
            println!("{}", serde_json::to_string_pretty(&run_gtex_gencode(Path::new(&gtex), Path::new(&gencode), max_genes)?)?);
        }
        _ => {
            let max_rows: usize = env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(500);
            run_parquet_dir(arg1, max_rows)?;
        }
    }
    Ok(())
}
