// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `omnimind-mps-export` — exportação NATIVA do MPS (`l_out-*`) para NPZ + metricas.
//!
//! Le `mps.bin` (float32, layer-major) e `mps.bin.meta` ("n_layers hidden"),
//! calcula as mesmas metricas do Python (`_compute_mps_from_vecs` em
//! `omni_worker/.../erika_gguf_server.py`) e grava um NPZ compativel
//! (`vectors` float16, `model`, `ts`, `task`) mais um sidecar JSON de metricas.
//!
//! Uso:
//!   omnimind-mps-export --mps /tmp/mps.bin --out /tmp/act.npz \
//!     --model erika-27b --ts 2026-... --task extraction

use std::env;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use nalgebra::{DMatrix, SVD};
use serde_json::{json, Value};

const MAX_DIM_SITES: usize = 11;

struct Args {
    mps: PathBuf,
    meta: PathBuf,
    out: PathBuf,
    metrics_out: PathBuf,
    model: String,
    ts: String,
    task: String,
}

fn usage() -> ! {
    eprintln!(
        "usage: omnimind-mps-export --mps FILE [--meta FILE] --out NPZ \
         [--metrics-out JSON] [--model ID] [--ts TS] [--task TASK]"
    );
    std::process::exit(2);
}

fn parse_args() -> Args {
    let argv: Vec<String> = env::args().skip(1).collect();
    let mut mps = None;
    let mut meta = None;
    let mut out = None;
    let mut metrics_out = None;
    let mut model = "erika".to_string();
    let mut ts = String::new();
    let mut task = "extraction".to_string();

    let mut i = 0;
    while i < argv.len() {
        match argv[i].as_str() {
            "--mps" => {
                i += 1;
                mps = Some(PathBuf::from(argv.get(i).expect("--mps needs a value")));
            }
            "--meta" => {
                i += 1;
                meta = Some(PathBuf::from(argv.get(i).expect("--meta needs a value")));
            }
            "--out" => {
                i += 1;
                out = Some(PathBuf::from(argv.get(i).expect("--out needs a value")));
            }
            "--metrics-out" => {
                i += 1;
                metrics_out = Some(PathBuf::from(
                    argv.get(i).expect("--metrics-out needs a value"),
                ));
            }
            "--model" => {
                i += 1;
                model = argv.get(i).expect("--model needs a value").to_string();
            }
            "--ts" => {
                i += 1;
                ts = argv.get(i).expect("--ts needs a value").to_string();
            }
            "--task" => {
                i += 1;
                task = argv.get(i).expect("--task needs a value").to_string();
            }
            "-h" | "--help" => usage(),
            other => {
                eprintln!("unknown argument: {other}");
                usage();
            }
        }
        i += 1;
    }

    let mps = mps.unwrap_or_else(|| usage());
    let out = out.unwrap_or_else(|| usage());
    let meta = meta.unwrap_or_else(|| PathBuf::from(format!("{}.meta", mps.display())));
    let metrics_out =
        metrics_out.unwrap_or_else(|| PathBuf::from(format!("{}.metrics.json", out.display())));
    if ts.is_empty() {
        ts = chrono::Utc::now().to_string();
    }

    Args {
        mps,
        meta,
        out,
        metrics_out,
        model,
        ts,
        task,
    }
}

fn read_meta(path: &Path) -> Result<(usize, usize), String> {
    let raw =
        fs::read_to_string(path).map_err(|e| format!("read {} failed: {e}", path.display()))?;
    let mut parts = raw.split_whitespace();
    let n: usize = parts
        .next()
        .ok_or_else(|| "empty meta".to_string())?
        .parse()
        .map_err(|e| format!("bad n_layers: {e}"))?;
    let d: usize = parts
        .next()
        .ok_or_else(|| "missing hidden dim".to_string())?
        .parse()
        .map_err(|e| format!("bad hidden dim: {e}"))?;
    if n == 0 || d == 0 {
        return Err("meta must have n_layers > 0 and hidden > 0".to_string());
    }
    Ok((n, d))
}

fn read_mps(path: &Path, n: usize, d: usize) -> Result<Vec<f32>, String> {
    let raw = fs::read(path).map_err(|e| format!("read {} failed: {e}", path.display()))?;
    let expected = n
        .checked_mul(d)
        .and_then(|v| v.checked_mul(4))
        .ok_or("size overflow")?;
    if raw.len() < expected {
        return Err(format!(
            "MPS too small: {} bytes, expected {expected} ({n}x{d}x4)",
            raw.len()
        ));
    }
    let mut values = Vec::with_capacity(n * d);
    for chunk in raw[..expected].as_chunks::<4>().0 {
        values.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
    }
    Ok(values)
}

fn svd_values(matrix: DMatrix<f32>) -> Vec<f32> {
    SVD::new(matrix, false, false)
        .singular_values
        .iter()
        .copied()
        .collect()
}

fn factor_sites(d: usize) -> Vec<usize> {
    let mut odd = d;
    let mut twos = 0usize;
    while odd.is_multiple_of(2) && odd > 1 {
        odd /= 2;
        twos += 1;
    }
    if odd > 1 && twos < MAX_DIM_SITES {
        let mut sites = vec![odd];
        sites.extend(std::iter::repeat_n(2, twos));
        return sites;
    }
    if odd == 1 {
        return vec![2; twos];
    }
    let n = MAX_DIM_SITES.min(8);
    let base = d / n;
    let rem = d % n;
    (0..n)
        .map(|i| if i < rem { base + 1 } else { base })
        .collect()
}

fn bond_dims(vec: &[f32]) -> Vec<usize> {
    let sites = factor_sites(vec.len());
    let mut ranks = Vec::new();
    for cut in 0..sites.len().saturating_sub(1) {
        let left: usize = sites[..=cut].iter().product();
        let right: usize = sites[cut + 1..].iter().product();
        let matrix = DMatrix::from_row_slice(left, right, vec);
        let s = svd_values(matrix);
        let rank = if s.is_empty() {
            1
        } else {
            let s0 = s[0];
            s.iter().filter(|&&v| v > s0 * 1e-3).count()
        };
        ranks.push(rank);
    }
    ranks
}

fn ipr(vec: &[f32]) -> f64 {
    let v2: f64 = vec
        .iter()
        .map(|&x| {
            let x = x as f64;
            x * x
        })
        .sum();
    let s4: f64 = vec
        .iter()
        .map(|&x| {
            let x = x as f64;
            let x2 = x * x;
            x2 * x2
        })
        .sum();
    if s4 > 1e-12 {
        (v2 * v2) / s4 / vec.len() as f64
    } else {
        0.0
    }
}

fn hub_indices(n: usize) -> Vec<usize> {
    let mut hubs: Vec<usize> = vec![0, n / 4, n / 2, (3 * n) / 4, n - 1];
    hubs.sort_unstable();
    hubs.dedup();
    hubs
}

fn isqrt_div(d: usize) -> usize {
    let mut d1 = (d as f64).sqrt() as usize;
    while d1 > 1 && !d.is_multiple_of(d1) {
        d1 -= 1;
    }
    d1.max(1)
}

fn round4(x: f64) -> f64 {
    (x * 10_000.0).round() / 10_000.0
}

fn round6(x: f64) -> f64 {
    (x * 1_000_000.0).round() / 1_000_000.0
}

fn compute_metrics(flat: &[f32], n: usize, d: usize) -> (Value, Value, Value) {
    let rows: Vec<&[f32]> = (0..n).map(|i| &flat[i * d..(i + 1) * d]).collect();
    let mut layers_summary = Vec::with_capacity(n);
    for (idx, v) in rows.iter().enumerate() {
        let norm = v
            .iter()
            .map(|&x| (x as f64) * (x as f64))
            .sum::<f64>()
            .sqrt();
        let mean = v.iter().map(|&x| x as f64).sum::<f64>() / v.len() as f64;
        let std = v
            .iter()
            .map(|&x| {
                let dx = x as f64 - mean;
                dx * dx
            })
            .sum::<f64>()
            / v.len() as f64;
        layers_summary.push(json!({
            "layer": idx,
            "norm": round4(norm),
            "mean": round6(mean),
            "std": round4(std.sqrt()),
        }));
    }

    let hubs = hub_indices(n);
    let d1 = isqrt_div(d);
    let d2 = d / d1;
    let full = DMatrix::from_row_slice(n, d, flat);

    let mut chi_vals = Vec::new();
    let mut ent_vals = Vec::new();
    let mut bond_max_vals = Vec::new();
    let mut ipr_vals = Vec::new();

    for &idx in &hubs {
        let v = rows[idx];
        let mat = DMatrix::from_row_slice(d1, d2, v);
        let s = svd_values(mat);
        let p: Vec<f64> = s
            .iter()
            .map(|&x| {
                let x = x as f64;
                x * x
            })
            .collect();
        let sum: f64 = p.iter().sum();
        if sum > 1e-12 {
            let terms: Vec<f64> = p
                .iter()
                .map(|&x| x / sum)
                .filter(|&x| x > 1e-12)
                .map(|x| x * x.ln())
                .collect();
            let svn: f64 = -terms.iter().sum::<f64>();
            let h_max = ((d1 * d2) as f64).ln();
            ent_vals.push(if h_max > 0.0 { svn / h_max } else { 0.0 });
            chi_vals.push(svn.exp());
        }
        let bonds = bond_dims(v);
        if let Some(max) = bonds.iter().max() {
            bond_max_vals.push(*max);
        }
        ipr_vals.push(ipr(v));
    }

    let s_traj = svd_values(full);
    let p_traj: Vec<f64> = s_traj
        .iter()
        .map(|&x| {
            let x = x as f64;
            x * x
        })
        .collect();
    let sum_traj: f64 = p_traj.iter().sum();
    let sum4: f64 = p_traj.iter().map(|&x| x * x).sum();
    let pr_traj = if sum4 > 1e-12 {
        round4((sum_traj * sum_traj) / sum4)
    } else {
        0.0
    };

    let contract_drift = if hubs.len() >= 2 {
        let a = rows[hubs[0]];
        let b = rows[hubs[hubs.len() - 1]];
        let dot: f64 = a.iter().zip(b).map(|(x, y)| *x as f64 * *y as f64).sum();
        let na: f64 = a
            .iter()
            .map(|&x| (x as f64) * (x as f64))
            .sum::<f64>()
            .sqrt();
        let nb: f64 = b
            .iter()
            .map(|&x| (x as f64) * (x as f64))
            .sum::<f64>()
            .sqrt();
        if na * nb > 1e-12 {
            round4(1.0 - dot / (na * nb))
        } else {
            0.0
        }
    } else {
        0.0
    };

    let mps = json!({
        "chi_eff_mean": if chi_vals.is_empty() { Value::Null } else { json!(round4(chi_vals.iter().sum::<f64>() / chi_vals.len() as f64)) },
        "chi_eff_max": if chi_vals.is_empty() { Value::Null } else { json!(round4(chi_vals.iter().copied().fold(0.0f64, f64::max))) },
        "svd_entropy_mean": if ent_vals.is_empty() { Value::Null } else { json!(round4(ent_vals.iter().sum::<f64>() / ent_vals.len() as f64)) },
        "bond_dim_max_mean": if bond_max_vals.is_empty() { Value::Null } else { json!((bond_max_vals.iter().sum::<usize>() as f64 / bond_max_vals.len() as f64 * 100.0).round() / 100.0) },
        "ipr_dim_mean": if ipr_vals.is_empty() { Value::Null } else { json!(round6(ipr_vals.iter().sum::<f64>() / ipr_vals.len() as f64)) },
        "ipr_mean": if ipr_vals.is_empty() { Value::Null } else { json!(round6(ipr_vals.iter().sum::<f64>() / ipr_vals.len() as f64)) },
        "pr_traj": pr_traj,
        "contract_drift": contract_drift,
    });

    let last = rows[n - 1];
    let motor_norm = last
        .iter()
        .map(|&x| (x as f64) * (x as f64))
        .sum::<f64>()
        .sqrt();
    let mean = last.iter().map(|&x| x as f64).sum::<f64>() / last.len() as f64;
    let std = last
        .iter()
        .map(|&x| {
            let dx = x as f64 - mean;
            dx * dx
        })
        .sum::<f64>()
        / last.len() as f64;
    let motor = json!({
        "motor_norm": round4(motor_norm),
        "motor_hidden_norm": round4(motor_norm),
        "motor_hidden_std": round4(std.sqrt()),
    });

    (Value::Array(layers_summary), motor, mps)
}

fn npy_header(descr: &str, shape: &[usize]) -> Vec<u8> {
    let shape_str = if shape.is_empty() {
        "()".to_string()
    } else {
        let inner: Vec<String> = shape.iter().map(|v| v.to_string()).collect();
        format!("({},)", inner.join(", "))
    };
    let mut header =
        format!("{{'descr': '{descr}', 'fortran_order': False, 'shape': {shape_str}, }}");
    let pad = (64 - ((header.len() + 1) % 64)) % 64;
    header.extend(std::iter::repeat_n(' ', pad));
    header.push('\n');
    let len = header.len();
    assert!(len <= u16::MAX as usize, "npy header too large");
    let mut out = b"\x93NUMPY\x01\x00".to_vec();
    out.extend_from_slice(&(len as u16).to_le_bytes());
    out.extend_from_slice(header.as_bytes());
    out
}

fn write_npy_vectors(
    zw: &mut zip::ZipWriter<File>,
    values: &[half::f16],
    n: usize,
    d: usize,
) -> Result<(), String> {
    let header = npy_header("<f2", &[n, d]);
    let mut data = Vec::with_capacity(values.len() * 2);
    for v in values {
        data.extend_from_slice(&v.to_bits().to_le_bytes());
    }
    zw.start_file("vectors.npy", zip::write::SimpleFileOptions::default())
        .map_err(|e| e.to_string())?;
    zw.write_all(&header).map_err(|e| e.to_string())?;
    zw.write_all(&data).map_err(|e| e.to_string())?;
    Ok(())
}

fn write_npy_string(zw: &mut zip::ZipWriter<File>, name: &str, value: &str) -> Result<(), String> {
    let max_len = value.chars().count().max(1);
    let descr = format!("<U{max_len}");
    let header = npy_header(&descr, &[]);
    let mut data = Vec::with_capacity(max_len * 4);
    for i in 0..max_len {
        let ch = value.chars().nth(i).unwrap_or('\0') as u32;
        data.extend_from_slice(&ch.to_le_bytes());
    }
    zw.start_file(
        format!("{name}.npy"),
        zip::write::SimpleFileOptions::default(),
    )
    .map_err(|e| e.to_string())?;
    zw.write_all(&header).map_err(|e| e.to_string())?;
    zw.write_all(&data).map_err(|e| e.to_string())?;
    Ok(())
}

fn run() -> Result<Value, String> {
    let args = parse_args();
    let (n, d) = read_meta(&args.meta)?;
    let flat = read_mps(&args.mps, n, d)?;
    let (layers, motor, mps) = compute_metrics(&flat, n, d);

    let values_f16: Vec<half::f16> = flat.iter().map(|&x| half::f16::from_f32(x)).collect();
    if let Some(parent) = args.out.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    {
        let file = File::create(&args.out).map_err(|e| e.to_string())?;
        let mut zw = zip::ZipWriter::new(file);
        write_npy_vectors(&mut zw, &values_f16, n, d)?;
        write_npy_string(&mut zw, "model", &args.model)?;
        write_npy_string(&mut zw, "ts", &args.ts)?;
        write_npy_string(&mut zw, "task", &args.task)?;
        zw.finish().map_err(|e| e.to_string())?;
    }

    let metrics = json!({
        "ok": true,
        "source": {
            "mps": args.mps.display().to_string(),
            "meta": args.meta.display().to_string(),
            "n_layers": n,
            "hidden_dim": d,
        },
        "npz": args.out.display().to_string(),
        "metrics_out": args.metrics_out.display().to_string(),
        "model": args.model,
        "ts": args.ts,
        "task": args.task,
        "layers": layers,
        "motor": motor,
        "mps_layer": mps,
    });
    fs::write(
        &args.metrics_out,
        serde_json::to_string_pretty(&metrics).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(metrics)
}

fn main() {
    match run() {
        Ok(metrics) => {
            println!(
                "{}",
                serde_json::json!({
                    "ok": true,
                    "npz": metrics["npz"],
                    "metrics_out": metrics.get("metrics_out").cloned().unwrap_or(Value::Null),
                    "n_layers": metrics["source"]["n_layers"],
                    "hidden_dim": metrics["source"]["hidden_dim"],
                    "mps_layer": metrics["mps_layer"],
                })
            );
        }
        Err(err) => {
            eprintln!("{}", serde_json::json!({"ok": false, "error": err}));
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn zip_writer_roundtrip_contains_npy_entries() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("out.npz");
        let file = File::create(&path).unwrap();
        let mut zw = zip::ZipWriter::new(file);
        write_npy_vectors(
            &mut zw,
            &[half::f16::from_f32(1.5), half::f16::from_f32(-2.0)],
            2,
            2,
        )
        .unwrap();
        write_npy_string(&mut zw, "model", "erika-27b").unwrap();
        zw.finish().unwrap();

        let file = File::open(&path).unwrap();
        let mut za = zip::ZipArchive::new(file).unwrap();
        assert_eq!(za.len(), 2);

        let mut names: Vec<String> = Vec::new();
        for i in 0..za.len() {
            names.push(za.by_index(i).unwrap().name().unwrap().to_string());
        }
        names.sort();
        assert_eq!(names, ["model.npy", "vectors.npy"]);

        let mut data = Vec::new();
        za.by_name("vectors.npy")
            .unwrap()
            .read_to_end(&mut data)
            .unwrap();
        assert!(data.starts_with(b"\x93NUMPY"), "not a NPY payload");
        assert_eq!(&data[data.len() - 4..], &[0x00, 0x3E, 0x00, 0xC0]);
    }
}
