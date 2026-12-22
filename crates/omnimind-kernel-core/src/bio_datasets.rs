// SPDX-License-Identifier: Apache-2.0
//! Pure-Rust multi-domain bio dataset runners (ENCODE Parquet/H5, Hi-C text & HDF5 .cool/.mcool,
//! MassSpecGym TSV, and GTEx v8 + GENCODE v47 GTF) with Q19 / Mesh-464D projection.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};

use arrow::array::{Array, Float32Array, Float64Array, Int32Array, Int64Array};
use arrow::datatypes::DataType;
use flate2::read::GzDecoder;
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::crossdomain_ingest::{
    ingest_knowledge_domain, KnowledgeDomainKind, KnowledgeDomainSignal,
};

#[derive(Debug, Clone, Serialize)]
pub struct FileHashCount {
    pub file: String,
    pub sha256: String,
    pub bytes: u64,
    pub rows: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct EncodeT1Report {
    pub group: &'static str,
    pub dir: String,
    pub parquets: Vec<FileHashCount>,
    pub tsv_rows: Option<usize>,
    pub deterministic_sample_rows: usize,
    pub q19_l1_norm_mean: f64,
    pub q19_max_distinct_count: usize,
    pub mesh_freud_mean: f64,
    pub mesh_dolto_mean: f64,
    pub mesh_klein_mean: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct HicMatrixMetrics {
    pub file: String,
    pub resolution: Option<String>,
    pub matrix_dim: usize,
    pub nonzero_entries: usize,
    pub symmetry_max_diff: f64,
    pub asymmetry_count: usize,
    pub pc1_explained_var_ratio: f64,
    pub row_marginal_shannon_entropy: f64,
    pub q19_argmax: usize,
    pub mesh_freud: f64,
    pub mesh_dolto: f64,
    pub mesh_klein: f64,
    #[serde(skip_serializing)]
    pub pc1_vector: Vec<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct HicPairwiseReplicate {
    pub file_a: String,
    pub file_b: String,
    pub pc1_spearman_abs: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct HicSuiteReport {
    pub group: &'static str,
    pub files: Vec<HicMatrixMetrics>,
    pub replicate_correlations: Vec<HicPairwiseReplicate>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MassSpecReport {
    pub group: &'static str,
    pub path: String,
    pub spectra_processed: usize,
    pub bins: usize,
    pub q19_l1_norm_mean: f64,
    pub q19_max_distinct_count: usize,
    pub mesh_freud_mean: f64,
    pub mesh_dolto_mean: f64,
    pub mesh_klein_mean: f64,
    pub mesh_conflict_mean: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct LocusSummary {
    pub gene_symbol: String,
    pub transcripts: usize,
    pub exons: usize,
    pub gtex_matched: bool,
    pub gtex_max_tpm: f64,
    pub gtex_mean_tpm: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct GtexGencodeReport {
    pub group: &'static str,
    pub gtex_path: String,
    pub gencode_path: String,
    pub gencode_genes_indexed: usize,
    pub gtex_genes_projected: usize,
    pub gtex_tissues: usize,
    pub q19_l1_norm_mean: f64,
    pub q19_max_distinct_count: usize,
    pub mesh_freud_mean: f64,
    pub mesh_dolto_mean: f64,
    pub mesh_klein_mean: f64,
    pub target_loci: Vec<LocusSummary>,
}

fn sha256_file(path: &Path) -> Result<(String, u64), Box<dyn std::error::Error>> {
    let mut f = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65536];
    let mut total = 0u64;
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        total += n as u64;
    }
    Ok((format!("{:x}", hasher.finalize()), total))
}

pub fn extract_row_observables(batch: &arrow::record_batch::RecordBatch, row: usize) -> Vec<f64> {
    let mut obs = Vec::new();
    for (col_idx, field) in batch.schema().fields().iter().enumerate() {
        let arr = batch.column(col_idx);
        if arr.is_null(row) {
            continue;
        }
        let val = match field.data_type() {
            DataType::Float64 => arr.as_any().downcast_ref::<Float64Array>().map(|a| a.value(row)),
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

fn project_obs(obs: Vec<f64>) -> ([f64; 19], f64, f64, f64, f64) {
    let sig = KnowledgeDomainSignal {
        domain: KnowledgeDomainKind::BiologicalCellular,
        observables: obs,
        novelty: 0.5,
        coherence: 0.5,
        contradiction_density: 0.5,
        processing_cost: 0.1,
    };
    let coupling = ingest_knowledge_domain(&sig);
    (
        coupling.projection.q19,
        coupling.mesh_464.freud,
        coupling.mesh_464.dolto,
        coupling.mesh_464.klein,
        coupling.mesh_464.reg_conflict,
    )
}

pub fn run_encode_t1(base_dir: &Path, max_rows: usize) -> Result<EncodeT1Report, Box<dyn std::error::Error>> {
    let pq_dir = if base_dir.join("parquet").is_dir() {
        base_dir.join("parquet")
    } else {
        base_dir.to_path_buf()
    };
    let mut pq_files: Vec<PathBuf> = std::fs::read_dir(&pq_dir)?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("parquet"))
        .collect();
    pq_files.sort();

    let mut parquets = Vec::new();
    let mut sample_obs_rows = 0usize;
    let mut max_q19_keys: BTreeSet<u64> = BTreeSet::new();
    let (mut l1_sum, mut freud_sum, mut dolto_sum, mut klein_sum) = (0.0, 0.0, 0.0, 0.0);

    for p in &pq_files {
        let (sha, bytes) = sha256_file(p)?;
        let file = File::open(p)?;
        let builder = ParquetRecordBatchReaderBuilder::try_new(file)?;
        let reader = builder.with_batch_size(2048).build()?;
        let mut rows = 0usize;
        for batch_res in reader {
            let batch = batch_res?;
            let n = batch.num_rows();
            rows += n;
            if sample_obs_rows < max_rows {
                for r in 0..n {
                    if sample_obs_rows >= max_rows {
                        break;
                    }
                    let obs = extract_row_observables(&batch, r);
                    if obs.is_empty() {
                        continue;
                    }
                    let (q19, freud, dolto, klein, _) = project_obs(obs);
                    let l1: f64 = q19.iter().map(|x| x.abs()).sum();
                    let max_val = q19.iter().copied().fold(0.0f64, f64::max);
                    max_q19_keys.insert((max_val * 1e9).round() as u64);
                    l1_sum += l1;
                    freud_sum += freud;
                    dolto_sum += dolto;
                    klein_sum += klein;
                    sample_obs_rows += 1;
                }
            }
        }
        parquets.push(FileHashCount {
            file: p.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            sha256: sha,
            bytes,
            rows,
        });
    }

    let tsv_path = base_dir.join("stage2_peaks").join("stage2_peaks.tsv");
    let tsv_rows = if tsv_path.is_file() {
        let reader = BufReader::new(File::open(&tsv_path)?);
        let cnt = reader.lines().count();
        Some(cnt.saturating_sub(1))
    } else {
        None
    };

    let denom = sample_obs_rows.max(1) as f64;
    Ok(EncodeT1Report {
        group: "Grupo1_ENCODE_ChIP",
        dir: base_dir.display().to_string(),
        parquets,
        tsv_rows,
        deterministic_sample_rows: sample_obs_rows,
        q19_l1_norm_mean: l1_sum / denom,
        q19_max_distinct_count: max_q19_keys.len(),
        mesh_freud_mean: freud_sum / denom,
        mesh_dolto_mean: dolto_sum / denom,
        mesh_klein_mean: klein_sum / denom,
    })
}

fn analyze_dense_hic_matrix(
    file_label: String,
    resolution: Option<String>,
    mat: &[Vec<f64>],
    nonzero_entries: usize,
) -> HicMatrixMetrics {
    let n = mat.len();
    let mut sym_max = 0.0f64;
    let mut asym_count = 0usize;
    let mut row_sums = vec![0.0f64; n];
    for i in 0..n {
        for j in 0..n {
            row_sums[i] += mat[i][j].abs();
            if j > i {
                let diff = (mat[i][j] - mat[j][i]).abs();
                if diff > sym_max {
                    sym_max = diff;
                }
                if diff > 1e-9 {
                    asym_count += 1;
                }
            }
        }
    }

    // Visibility normalization: M_norm[i][j] = M[i][j] / sqrt(r_i * r_j)
    let mut norm_mat = vec![vec![0.0f64; n]; n];
    let mut frob_sq = 0.0f64;
    for i in 0..n {
        for j in 0..n {
            let denom = (row_sums[i] * row_sums[j]).sqrt();
            if denom > 1e-12 {
                let v = mat[i][j] / denom;
                norm_mat[i][j] = v;
                frob_sq += v * v;
            }
        }
    }

    // Power iteration for top singular/eigen vector (PC1)
    let mut v = vec![if n > 0 { 1.0 / (n as f64).sqrt() } else { 0.0 }; n];
    let mut lambda1 = 0.0f64;
    if n > 0 && frob_sq > 1e-15 {
        for _ in 0..40 {
            let mut next = vec![0.0f64; n];
            for i in 0..n {
                let mut acc = 0.0;
                for j in 0..n {
                    acc += norm_mat[i][j] * v[j];
                }
                next[i] = acc;
            }
            let norm: f64 = next.iter().map(|x| x * x).sum::<f64>().sqrt();
            if norm <= 1e-15 {
                break;
            }
            lambda1 = norm;
            for x in &mut next {
                *x /= norm;
            }
            v = next;
        }
    }
    let pc1_var = if frob_sq > 1e-15 {
        ((lambda1 * lambda1) / frob_sq).clamp(0.0, 1.0)
    } else {
        0.0
    };

    // Shannon entropy of row marginals
    let total_sum: f64 = row_sums.iter().sum();
    let mut shannon = 0.0f64;
    if total_sum > 1e-15 {
        for &r in &row_sums {
            let p = r / total_sum;
            if p > 1e-15 {
                shannon -= p * p.ln();
            }
        }
    }

    let obs: Vec<f64> = if row_sums.is_empty() {
        vec![0.0]
    } else {
        row_sums.iter().take(64).copied().collect()
    };
    let (q19, freud, dolto, klein, _) = project_obs(obs);
    let q19_argmax = q19
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(idx, _)| idx)
        .unwrap_or(0);

    HicMatrixMetrics {
        file: file_label,
        resolution,
        matrix_dim: n,
        nonzero_entries,
        symmetry_max_diff: sym_max,
        asymmetry_count: asym_count,
        pc1_explained_var_ratio: pc1_var,
        row_marginal_shannon_entropy: shannon,
        q19_argmax,
        mesh_freud: freud,
        mesh_dolto: dolto,
        mesh_klein: klein,
        pc1_vector: v,
    }
}

fn ranks(xs: &[f64]) -> Vec<f64> {
    let mut indexed: Vec<(usize, f64)> = xs.iter().copied().enumerate().collect();
    indexed.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    let mut r = vec![0.0f64; xs.len()];
    let mut i = 0;
    while i < indexed.len() {
        let mut j = i + 1;
        while j < indexed.len() && (indexed[j].1 - indexed[i].1).abs() <= 1e-12 {
            j += 1;
        }
        let avg_rank = 0.5 * ((i + 1) + j) as f64;
        for k in i..j {
            r[indexed[k].0] = avg_rank;
        }
        i = j;
    }
    r
}

pub fn spearman_abs(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len().min(b.len());
    if n < 3 {
        return 0.0;
    }
    let ra = ranks(&a[..n]);
    let rb = ranks(&b[..n]);
    let mean_a = ra.iter().sum::<f64>() / n as f64;
    let mean_b = rb.iter().sum::<f64>() / n as f64;
    let mut num = 0.0;
    let mut da2 = 0.0;
    let mut db2 = 0.0;
    for i in 0..n {
        let da = ra[i] - mean_a;
        let db = rb[i] - mean_b;
        num += da * db;
        da2 += da * da;
        db2 += db * db;
    }
    let denom = (da2 * db2).sqrt();
    if denom <= 1e-15 {
        0.0
    } else {
        (num / denom).abs()
    }
}

pub fn run_hic_ecoli(dir: &Path) -> Result<HicSuiteReport, Box<dyn std::error::Error>> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.to_string_lossy().ends_with(".matrix.txt.gz"))
        .collect();
    files.sort();

    let mut metrics = Vec::new();
    for p in &files {
        let gz = GzDecoder::new(File::open(p)?);
        let reader = BufReader::new(gz);
        let mut mat: Vec<Vec<f64>> = Vec::new();
        let mut nz = 0usize;
        for line_res in reader.lines() {
            let line = line_res?;
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let row: Vec<f64> = trimmed
                .split_whitespace()
                .filter_map(|tok| tok.parse::<f64>().ok())
                .collect();
            if !row.is_empty() {
                nz += row.iter().filter(|&&x| x.abs() > 0.0).count();
                mat.push(row);
            }
        }
        let dim = mat.len();
        for r in &mut mat {
            r.resize(dim, 0.0);
        }
        metrics.push(analyze_dense_hic_matrix(
            p.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            Some("10kb".to_string()),
            &mat,
            nz,
        ));
    }

    let mut reps = Vec::new();
    for i in 0..metrics.len() {
        for j in (i + 1)..metrics.len() {
            reps.push(HicPairwiseReplicate {
                file_a: metrics[i].file.clone(),
                file_b: metrics[j].file.clone(),
                pc1_spearman_abs: spearman_abs(&metrics[i].pc1_vector, &metrics[j].pc1_vector),
            });
        }
    }

    Ok(HicSuiteReport {
        group: "Grupo2_HiC_Ecoli_Text",
        files: metrics,
        replicate_correlations: reps,
    })
}

#[cfg(feature = "bio-hdf5")]
fn read_cooler_hdf5(
    h5_path: &Path,
    display_name: String,
    coarse_bins: usize,
) -> Result<HicMatrixMetrics, Box<dyn std::error::Error>> {
    let file = hdf5_metno::File::open(h5_path)?;
    let (group_prefix, res_label) = if let Ok(res_grp) = file.group("resolutions") {
        let mut names = res_grp.member_names()?;
        names.sort_by_key(|s| s.parse::<u64>().unwrap_or(u64::MAX));
        let chosen = names
            .iter()
            .rev()
            .find(|s| s.parse::<u64>().unwrap_or(0) >= 50000)
            .or_else(|| names.last())
            .cloned()
            .ok_or("no resolutions in mcool")?;
        (format!("resolutions/{chosen}"), Some(chosen))
    } else {
        (String::new(), None)
    };

    let prefix = if group_prefix.is_empty() {
        String::new()
    } else {
        format!("{group_prefix}/")
    };
    let bin1 = file.dataset(&format!("{prefix}pixels/bin1_id"))?.read_1d::<u64>()?;
    let bin2 = file.dataset(&format!("{prefix}pixels/bin2_id"))?.read_1d::<u64>()?;
    let count = file.dataset(&format!("{prefix}pixels/count"))?.read_1d::<f64>()?;
    let n_bins = file.dataset(&format!("{prefix}bins/start"))?.size();

    let dim = coarse_bins.max(16).min(n_bins.max(16));
    let mut mat = vec![vec![0.0f64; dim]; dim];
    let len = bin1.len().min(bin2.len()).min(count.len());
    let mut nz = 0usize;
    for idx in 0..len {
        let b1 = ((bin1[idx] as usize) * dim) / n_bins.max(1);
        let b2 = ((bin2[idx] as usize) * dim) / n_bins.max(1);
        let c = count[idx];
        if b1 < dim && b2 < dim && c.is_finite() {
            mat[b1][b2] += c;
            if b1 != b2 {
                mat[b2][b1] += c;
            }
            nz += 1;
        }
    }
    Ok(analyze_dense_hic_matrix(display_name, res_label, &mat, nz))
}

#[cfg(not(feature = "bio-hdf5"))]
fn read_cooler_hdf5(
    _h5_path: &Path,
    _display_name: String,
    _coarse_bins: usize,
) -> Result<HicMatrixMetrics, Box<dyn std::error::Error>> {
    Err("omnimind-kernel-core built without bio-hdf5 feature (requires libhdf5-dev)".into())
}

pub fn run_hic_hdf5(target: &Path, coarse_bins: usize) -> Result<HicSuiteReport, Box<dyn std::error::Error>> {
    let mut candidates = Vec::new();
    if target.is_file() {
        candidates.push(target.to_path_buf());
    } else if target.is_dir() {
        let mut stack = vec![target.to_path_buf()];
        while let Some(d) = stack.pop() {
            if let Ok(rd) = std::fs::read_dir(&d) {
                for ent in rd.flatten() {
                    let p = ent.path();
                    if p.is_dir() {
                        stack.push(p);
                    } else {
                        let s = p.to_string_lossy();
                        if s.ends_with(".mcool") || s.ends_with(".cool") || s.ends_with(".cool.gz") {
                            candidates.push(p);
                        }
                    }
                }
            }
        }
        candidates.sort();
    }

    let mut files = Vec::new();
    for p in &candidates {
        let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if name.ends_with(".cool.gz") {
            let tmp_path = std::env::temp_dir().join(format!(
                "omnimind_cool_{}.cool",
                name.trim_end_matches(".gz")
            ));
            {
                let mut gz = GzDecoder::new(File::open(p)?);
                let mut out = File::create(&tmp_path)?;
                std::io::copy(&mut gz, &mut out)?;
            }
            let res = read_cooler_hdf5(&tmp_path, name, coarse_bins);
            let _ = std::fs::remove_file(&tmp_path);
            files.push(res?);
        } else {
            files.push(read_cooler_hdf5(p, name, coarse_bins)?);
        }
    }

    let mut reps = Vec::new();
    for i in 0..files.len() {
        for j in (i + 1)..files.len() {
            reps.push(HicPairwiseReplicate {
                file_a: files[i].file.clone(),
                file_b: files[j].file.clone(),
                pc1_spearman_abs: spearman_abs(&files[i].pc1_vector, &files[j].pc1_vector),
            });
        }
    }

    Ok(HicSuiteReport {
        group: "Grupo3_HiC_HDF5_Cool_Mcool",
        files,
        replicate_correlations: reps,
    })
}

pub fn run_massspec_tsv(path: &Path, max_rows: usize) -> Result<MassSpecReport, Box<dyn std::error::Error>> {
    let reader = BufReader::new(File::open(path)?);
    let mut lines = reader.lines();
    let header_line = lines.next().ok_or("empty MassSpecGym TSV")??;
    let cols: Vec<&str> = header_line.split('\t').collect();
    let mzs_idx = cols.iter().position(|&c| c == "mzs").ok_or("missing mzs column")?;
    let int_idx = cols
        .iter()
        .position(|&c| c == "intensities")
        .ok_or("missing intensities column")?;

    let bins = 64usize;
    let mut max_q19_keys: BTreeSet<u64> = BTreeSet::new();
    let (mut l1_sum, mut freud_sum, mut dolto_sum, mut klein_sum, mut conflict_sum) =
        (0.0, 0.0, 0.0, 0.0, 0.0);
    let mut count = 0usize;

    for line_res in lines {
        if count >= max_rows {
            break;
        }
        let line = line_res?;
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() <= mzs_idx.max(int_idx) {
            continue;
        }
        let mzs: Vec<f64> = fields[mzs_idx]
            .split(',')
            .filter_map(|x| x.trim().parse::<f64>().ok())
            .collect();
        let ints: Vec<f64> = fields[int_idx]
            .split(',')
            .filter_map(|x| x.trim().parse::<f64>().ok())
            .collect();
        if mzs.is_empty() || mzs.len() != ints.len() {
            continue;
        }
        let mut hist = vec![0.0f64; bins];
        for (&mz, &inten) in mzs.iter().zip(ints.iter()) {
            if mz.is_finite() && inten.is_finite() && mz >= 0.0 {
                let b = ((mz / 1200.0) * (bins as f64)).floor() as usize;
                let b = b.min(bins - 1);
                hist[b] += inten.abs();
            }
        }
        let (q19, freud, dolto, klein, conflict) = project_obs(hist);
        let l1: f64 = q19.iter().map(|x| x.abs()).sum();
        let max_val = q19.iter().copied().fold(0.0f64, f64::max);
        max_q19_keys.insert((max_val * 1e9).round() as u64);
        l1_sum += l1;
        freud_sum += freud;
        dolto_sum += dolto;
        klein_sum += klein;
        conflict_sum += conflict;
        count += 1;
    }

    let denom = count.max(1) as f64;
    Ok(MassSpecReport {
        group: "Grupo4_MassSpecGym",
        path: path.display().to_string(),
        spectra_processed: count,
        bins,
        q19_l1_norm_mean: l1_sum / denom,
        q19_max_distinct_count: max_q19_keys.len(),
        mesh_freud_mean: freud_sum / denom,
        mesh_dolto_mean: dolto_sum / denom,
        mesh_klein_mean: klein_sum / denom,
        mesh_conflict_mean: conflict_sum / denom,
    })
}

pub fn run_gtex_gencode(
    gtex_gct_gz: &Path,
    gencode_gtf_gz: &Path,
    max_genes: usize,
) -> Result<GtexGencodeReport, Box<dyn std::error::Error>> {
    // 1. Index GENCODE v47 transcripts & exons per gene_name
    let mut gene_counts: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    {
        let reader = BufReader::new(GzDecoder::new(File::open(gencode_gtf_gz)?));
        for line_res in reader.lines() {
            let line = line_res?;
            if line.starts_with('#') {
                continue;
            }
            let mut cols = line.split('\t');
            let _seq = cols.next();
            let _src = cols.next();
            let feature = match cols.next() {
                Some(f) => f,
                None => continue,
            };
            if feature != "transcript" && feature != "exon" {
                continue;
            }
            let attrs = match line.rsplit('\t').next() {
                Some(a) => a,
                None => continue,
            };
            if let Some(pos) = attrs.find("gene_name \"") {
                let rest = &attrs[pos + 11..];
                if let Some(end) = rest.find('"') {
                    let sym = &rest[..end];
                    let entry = gene_counts.entry(sym.to_string()).or_insert((0, 0));
                    if feature == "transcript" {
                        entry.0 += 1;
                    } else {
                        entry.1 += 1;
                    }
                }
            }
        }
    }

    // 2. Stream GTEx v8 median TPM (.gct.gz)
    let reader = BufReader::new(GzDecoder::new(File::open(gtex_gct_gz)?));
    let mut lines = reader.lines();
    let _ver = lines.next();
    let _dims = lines.next();
    let header = lines.next().ok_or("missing GTEx header")??;
    let tissues = header.split('\t').count().saturating_sub(2);

    let mut target_map: BTreeMap<&'static str, (bool, f64, f64)> = BTreeMap::new();
    target_map.insert("SRL", (false, 0.0, 0.0));
    target_map.insert("LINC03112", (false, 0.0, 0.0));

    let mut max_q19_keys: BTreeSet<u64> = BTreeSet::new();
    let (mut l1_sum, mut freud_sum, mut dolto_sum, mut klein_sum) = (0.0, 0.0, 0.0, 0.0);
    let mut projected = 0usize;

    for line_res in lines {
        let line = line_res?;
        let mut fields = line.split('\t');
        let _ensg = fields.next();
        let sym = match fields.next() {
            Some(s) => s,
            None => continue,
        };
        let is_target = sym == "SRL" || sym == "LINC03112";
        if projected >= max_genes && !is_target {
            continue;
        }
        let mut obs: Vec<f64> = fields
            .filter_map(|x| x.parse::<f64>().ok())
            .map(|v| (v.max(0.0) + 1.0).ln())
            .collect();
        if obs.is_empty() {
            continue;
        }
        if is_target {
            let max_v = obs.iter().copied().fold(0.0f64, f64::max);
            let mean_v = obs.iter().sum::<f64>() / obs.len() as f64;
            if let Some(slot) = target_map.get_mut(sym) {
                *slot = (true, max_v, mean_v);
            }
        }
        if projected < max_genes {
            if let Some(&(tx, ex)) = gene_counts.get(sym) {
                obs.push((tx as f64 + 1.0).ln());
                obs.push((ex as f64 + 1.0).ln());
            }
            let (q19, freud, dolto, klein, _) = project_obs(obs);
            let l1: f64 = q19.iter().map(|x| x.abs()).sum();
            let max_val = q19.iter().copied().fold(0.0f64, f64::max);
            max_q19_keys.insert((max_val * 1e9).round() as u64);
            l1_sum += l1;
            freud_sum += freud;
            dolto_sum += dolto;
            klein_sum += klein;
            projected += 1;
        }
    }

    let target_loci = ["SRL", "LINC03112"]
        .iter()
        .map(|&sym| {
            let (tx, ex) = gene_counts.get(sym).copied().unwrap_or((0, 0));
            let (matched, max_tpm, mean_tpm) = target_map.get(sym).copied().unwrap_or((false, 0.0, 0.0));
            LocusSummary {
                gene_symbol: sym.to_string(),
                transcripts: tx,
                exons: ex,
                gtex_matched: matched,
                gtex_max_tpm: max_tpm,
                gtex_mean_tpm: mean_tpm,
            }
        })
        .collect();

    let denom = projected.max(1) as f64;
    Ok(GtexGencodeReport {
        group: "Grupo5_GTEx_GENCODE",
        gtex_path: gtex_gct_gz.display().to_string(),
        gencode_path: gencode_gtf_gz.display().to_string(),
        gencode_genes_indexed: gene_counts.len(),
        gtex_genes_projected: projected,
        gtex_tissues: tissues,
        q19_l1_norm_mean: l1_sum / denom,
        q19_max_distinct_count: max_q19_keys.len(),
        mesh_freud_mean: freud_sum / denom,
        mesh_dolto_mean: dolto_sum / denom,
        mesh_klein_mean: klein_sum / denom,
        target_loci,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hic_symmetry_and_spearman() {
        let mat = vec![
            vec![10.0, 2.0, 1.0],
            vec![2.0, 8.0, 3.0],
            vec![1.0, 3.0, 12.0],
        ];
        let m = analyze_dense_hic_matrix("toy.matrix".to_string(), None, &mat, 9);
        assert!(m.symmetry_max_diff < 1e-12);
        assert_eq!(m.asymmetry_count, 0);
        assert!(m.pc1_explained_var_ratio > 0.5);
        assert!((spearman_abs(&[1.0, 2.0, 3.0], &[10.0, 20.0, 30.0]) - 1.0).abs() < 1e-9);
    }
}
