// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Benchmark do motor Φ*/Φ_G nativo (D = 15 e D = 27, método espectral).
//!
//! Uso:
//!   cargo run --release -p omnimind-iit --example bench_gaussian_phi
//!
//! O gerador é um LCG determinístico — mesma entrada em qualquer máquina,
//! sem RNG externo. Comparação honesta: o tempo Python equivalente
//! (`scripts/mesh/mesh_continuous_phi.py --validate`) deve ser medido no
//! mesmo host antes de qualquer afirmação de speedup.

use nalgebra::DMatrix;
use omnimind_iit::{compute_gaussian_phi_star, GaussianPhiStarConfig, PhiStarMethod};
use std::time::Instant;

/// LCG determinístico (mesma família dos testes do crate).
struct Lcg(u64);
impl Lcg {
    fn next_f64(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 11) as f64) / ((1u64 << 53) as f64)
    }
}

/// Média das colunas [a, b) na linha `i`.
fn row_block_mean(x: &DMatrix<f64>, i: usize, a: usize, b: usize) -> f64 {
    let mut s = 0.0;
    for j in a..b {
        s += x[(i, j)];
    }
    s / ((b - a) as f64)
}

/// Dois blocos acoplados + bloco periférico (D variável), como o caso D=15
/// do fixture de paridade.
fn make_series(t: usize, d: usize, seed: u64) -> DMatrix<f64> {
    let mut rng = Lcg(seed);
    let mut x = DMatrix::<f64>::zeros(t, d);
    for i in 0..t {
        for j in 0..d {
            x[(i, j)] = rng.next_f64() - 0.5;
        }
    }
    let third = d / 3;
    for i in 0..t - 1 {
        let mut noise = || 0.05 * (rng.next_f64() - 0.5);
        for j in 0..third {
            x[(i + 1, j)] += 0.45 * row_block_mean(&x, i, 0, third) + noise();
        }
        for j in third..(2 * third) {
            x[(i + 1, j)] += 0.30 * row_block_mean(&x, i, third, 2 * third) + noise();
        }
        for j in (2 * third)..d {
            x[(i + 1, j)] += 0.20 * row_block_mean(&x, i, 2 * third, d) + noise();
        }
    }
    x
}

fn bench(d: usize, t: usize) {
    let x = make_series(t, d, 42);
    let cfg = GaussianPhiStarConfig {
        tau: 1,
        reg: 1e-8,
        method: PhiStarMethod::Spectral,
        max_exact_dim: 10,
    };
    // Aquecimento (alocações, page-in) + 5 medições
    let mut best = f64::INFINITY;
    let mut res = None;
    for i in 0..6 {
        let t0 = Instant::now();
        let r = compute_gaussian_phi_star(&x, &cfg).expect("cálculo falhou");
        let dt = t0.elapsed().as_secs_f64() * 1000.0;
        if i > 0 && dt < best {
            best = dt;
        }
        res = Some(r);
    }
    let r = res.unwrap();
    println!(
        "D={d:2} T={t} método={} partições={:3} Φ*={:.6} Φ*_norm={:.6} λ₂={:.6} | melhor={best:.2} ms",
        r.bisection_method,
        r.partitions_evaluated,
        r.phi_star,
        r.phi_star_normalized,
        r.spectral_lambda_2.unwrap_or(f64::NAN),
    );
}

fn main() {
    println!("bench Φ*/Φ_G nativo (omnimind-iit) — release");
    bench(15, 1200);
    bench(27, 300);
    bench(27, 2000);
}
