// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `omnimind-vector`: Vector search primitives for Qdrant sync and neuro/genetic embeddings
//! (BICAN, BHA2, 384D/16D corpus), supporting both `f32` cosine similarity and ternary-quantized search.

use omnimind_ternary::{decode_f32_to_trits, Trit};

/// Computes cosine similarity between two `f32` slices of equal length.
/// Returns `0.0` on empty slices or zero-norm vectors.
#[inline]
pub fn cosine_similarity_f32(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let mut dot = 0.0f64;
    let mut na = 0.0f64;
    let mut nb = 0.0f64;
    for (&x, &y) in a.iter().zip(b.iter()) {
        let xf = x as f64;
        let yf = y as f64;
        dot += xf * yf;
        na += xf * xf;
        nb += yf * yf;
    }
    let denom = (na * nb).sqrt();
    if denom > 0.0 {
        (dot / denom) as f32
    } else {
        0.0
    }
}

/// Computes squared Euclidean (L2) distance between two `f32` slices.
#[inline]
pub fn l2_sq_f32(a: &[f32], b: &[f32]) -> f32 {
    a.iter()
        .zip(b.iter())
        .map(|(&x, &y)| {
            let d = x - y;
            d * d
        })
        .sum()
}

/// Computes ternary dot product `sum_i (a_i * b_i)` over two `Trit` slices.
#[inline]
pub fn ternary_dot(a: &[Trit], b: &[Trit]) -> i32 {
    a.iter()
        .zip(b.iter())
        .map(|(&x, &y)| (x.as_i8() as i32) * (y.as_i8() as i32))
        .sum()
}

/// Top-K cosine search over a flat row-major `corpus` of `n` vectors of dimension `dim`.
/// Returns `(index, score)` sorted descending by cosine similarity.
pub fn topk_cosine_f32(query: &[f32], corpus_flat: &[f32], dim: usize, k: usize) -> Vec<(usize, f32)> {
    if dim == 0 || query.len() != dim || k == 0 || corpus_flat.len() % dim != 0 {
        return Vec::new();
    }
    let n = corpus_flat.len() / dim;
    let mut scored: Vec<(usize, f32)> = (0..n)
        .map(|i| {
            let row = &corpus_flat[i * dim..(i + 1) * dim];
            (i, cosine_similarity_f32(query, row))
        })
        .collect();
    scored.sort_by(|a, b| b.1.total_cmp(&a.1));
    scored.truncate(k);
    scored
}

/// Ternary-quantized top-K search: quantizes `query` and `corpus_flat` using `threshold`
/// (`TRMU` deadzone) and ranks by normalized ternary cosine similarity.
pub fn topk_ternary_quantized(
    query: &[f32],
    corpus_flat: &[f32],
    dim: usize,
    k: usize,
    threshold: f32,
) -> Vec<(usize, f32)> {
    if dim == 0 || query.len() != dim || k == 0 || corpus_flat.len() % dim != 0 {
        return Vec::new();
    }
    let q_trits = decode_f32_to_trits(query, threshold);
    let q_nnz = q_trits.iter().filter(|&&t| t != Trit::Zero).count() as f64;
    if q_nnz == 0.0 {
        return Vec::new();
    }
    let n = corpus_flat.len() / dim;
    let mut scored: Vec<(usize, f32)> = (0..n)
        .map(|i| {
            let row = &corpus_flat[i * dim..(i + 1) * dim];
            let r_trits = decode_f32_to_trits(row, threshold);
            let r_nnz = r_trits.iter().filter(|&&t| t != Trit::Zero).count() as f64;
            let score = if r_nnz > 0.0 {
                (ternary_dot(&q_trits, &r_trits) as f64 / (q_nnz * r_nnz).sqrt()) as f32
            } else {
                0.0
            };
            (i, score)
        })
        .collect();
    scored.sort_by(|a, b| b.1.total_cmp(&a.1));
    scored.truncate(k);
    scored
}

/// Pre-quantized ternary vector index for fast repeated top-K queries over `N x dim` corpora.
#[derive(Debug, Clone)]
pub struct TernaryIndex {
    dim: usize,
    threshold: f32,
    trits: Vec<Trit>,
    inv_sqrt_nnz: Vec<f32>,
}

impl TernaryIndex {
    /// Builds a `TernaryIndex` from a flat row-major `f32` corpus of `n * dim` values.
    pub fn from_f32_corpus(corpus_flat: &[f32], dim: usize, threshold: f32) -> Option<Self> {
        if dim == 0 || corpus_flat.len() % dim != 0 {
            return None;
        }
        let n = corpus_flat.len() / dim;
        let trits = decode_f32_to_trits(corpus_flat, threshold);
        let mut inv_sqrt_nnz = Vec::with_capacity(n);
        for i in 0..n {
            let row = &trits[i * dim..(i + 1) * dim];
            let nnz = row.iter().filter(|&&t| t != Trit::Zero).count() as f64;
            inv_sqrt_nnz.push(if nnz > 0.0 {
                (1.0 / nnz.sqrt()) as f32
            } else {
                0.0
            });
        }
        Some(Self {
            dim,
            threshold,
            trits,
            inv_sqrt_nnz,
        })
    }

    pub fn len(&self) -> usize {
        self.inv_sqrt_nnz.len()
    }

    pub fn is_empty(&self) -> bool {
        self.inv_sqrt_nnz.is_empty()
    }

    pub fn dim(&self) -> usize {
        self.dim
    }

    /// Queries the pre-quantized index with an `f32` vector, returning top-K `(index, score)`.
    pub fn search(&self, query: &[f32], k: usize) -> Vec<(usize, f32)> {
        if query.len() != self.dim || k == 0 || self.is_empty() {
            return Vec::new();
        }
        let q_trits = decode_f32_to_trits(query, self.threshold);
        let q_nnz = q_trits.iter().filter(|&&t| t != Trit::Zero).count() as f32;
        if q_nnz == 0.0 {
            return Vec::new();
        }
        let q_inv = 1.0 / q_nnz.sqrt();
        let n = self.len();
        let mut scored: Vec<(usize, f32)> = (0..n)
            .map(|i| {
                let r_inv = self.inv_sqrt_nnz[i];
                if r_inv == 0.0 {
                    return (i, 0.0);
                }
                let row = &self.trits[i * self.dim..(i + 1) * self.dim];
                let dot = ternary_dot(&q_trits, row) as f32;
                (i, dot * q_inv * r_inv)
            })
            .collect();
        scored.sort_by(|a, b| b.1.total_cmp(&a.1));
        scored.truncate(k);
        scored
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_topk_cosine_and_ternary() {
        let query = [1.0f32, 0.0, 0.0, 0.0];
        let corpus = [
            0.0, 1.0, 0.0, 0.0, // idx 0: orthogonal
            0.9, 0.1, 0.0, 0.0, // idx 1: closest
            -1.0, 0.0, 0.0, 0.0, // idx 2: opposite
        ];
        let top = topk_cosine_f32(&query, &corpus, 4, 2);
        assert_eq!(top.len(), 2);
        assert_eq!(top[0].0, 1);
        assert_eq!(top[1].0, 0);

        let top_t = topk_ternary_quantized(&query, &corpus, 4, 1, 0.2);
        assert_eq!(top_t[0].0, 1);
    }
}
