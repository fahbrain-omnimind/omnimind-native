// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Lê o lake Parquet de um `--state-dir` e imprime as linhas (auditoria).
//!
//! Uso: `lake_dump <state-dir> [--json]`

use omnimind_mesh::parquet_lake;

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(dir) = args.next() else {
        eprintln!("uso: lake_dump <state-dir> [--json]");
        std::process::exit(2);
    };
    let json = args.any(|a| a == "--json");
    let path = std::path::PathBuf::from(dir);
    match parquet_lake::scan(&path) {
        Ok(summary) => {
            println!(
                "lake root={} partitions={} rows={} last={:?}",
                summary.root.display(),
                summary.partitions,
                summary.rows,
                summary.last_file
            );
        }
        Err(err) => {
            eprintln!("scan falhou: {err}");
            std::process::exit(1);
        }
    }
    match parquet_lake::read_all(&path) {
        Ok(rows) => {
            for r in rows {
                if json {
                    println!("{}", serde_json::to_string(&r).unwrap());
                } else {
                    println!(
                        "cycle={} ts={:.3} op={} status={} norm_s={:.6} norm_proj64={:.6} res_N2={:.3e} res_RC={:.3e} w_orth={:.3e} n2={:.3e} r2={:.3e} c_fix={:.3e} lip={:.6} clinical={:.6} regulatory={:.6} anchor={} loss_local={:.6} loss_max={:.2} loss_norm={:.6} loss_total={:.6} false_self={:.6} regime={} confidence={:.6} parquet_ok=verified_at_write vector_dim={} vector_sha256={}",
                        r.cycle,
                        r.ts,
                        r.operator,
                        r.status,
                        r.norm_s,
                        r.norm_proj64,
                        r.res_n2,
                        r.res_rc,
                        r.w_orth,
                        r.n2_dev,
                        r.r2_dev,
                        r.c_fixed_point,
                        r.c_lipschitz,
                        r.clinical_norm,
                        r.regulatory_norm,
                        r.anchor_source,
                        r.loss_local,
                        r.loss_max,
                        r.loss_normalized,
                        r.loss_total,
                        r.false_self_dominance,
                        r.loss_regime,
                        r.operational_confidence,
                        r.vector.as_ref().map(|v| v.len()).unwrap_or(0),
                        r.vector_sha256.as_deref().unwrap_or("none")
                    );
                }
            }
        }
        Err(err) => {
            eprintln!("leitura falhou: {err}");
            std::process::exit(1);
        }
    }
}
