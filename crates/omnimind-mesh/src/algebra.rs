// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Álgebra densa `f64` usada pela malha 464D.
//!
//! Tudo aqui é implementado localmente — o crate não importa Python, não lê
//! dados do i5 e não depende de LAPACK. As rotinas são:
//!
//! - [`Mat`]: matriz densa row-major com multiplicação matriz-vetor,
//!   matriz-matriz (paralela por linhas via rayon), transposição e desvio de
//!   ortogonalidade `max |AᵀA − I|`.
//! - [`qr_reduced`] / [`qr_square`]: fatoração QR por refletoras de
//!   Householder, usada para gerar as matrizes ortogonais determinísticas
//!   `W` (464×464) e `X64` (64×464) do [`crate::mesh::Mesh464`].
//! - [`seed_matrix`]: matriz ortogonal determinística a partir de uma semente
//!   (equivalente algébrico de `numpy.random.default_rng(seed)` + `qr`),
//!   sem tocar RNG global.
//!
//! A convenção de sinal é a da referência Python: `W = Q · diag(sign(diag R))`,
//! de modo que `W` continua ortogonal e tem a mesma distribuição.

use rand::{RngCore, SeedableRng};
use rand_chacha::ChaCha20Rng;
use rayon::prelude::*;

/// Matriz densa `rows × cols` em `f64`, armazenada row-major.
#[derive(Clone, Debug, PartialEq)]
pub struct Mat {
    pub rows: usize,
    pub cols: usize,
    pub data: Vec<f64>,
}

impl Mat {
    /// Matriz de zeros.
    pub fn zeros(rows: usize, cols: usize) -> Self {
        Self {
            rows,
            cols,
            data: vec![0.0; rows * cols],
        }
    }

    /// Identidade `n × n`.
    pub fn identity(n: usize) -> Self {
        let mut m = Self::zeros(n, n);
        for i in 0..n {
            m.data[i * n + i] = 1.0;
        }
        m
    }

    /// Constrói a partir de linhas (todas do mesmo comprimento).
    pub fn from_rows(rows: &[Vec<f64>]) -> Self {
        let r = rows.len();
        let c = rows.first().map(|x| x.len()).unwrap_or(0);
        for row in rows {
            assert_eq!(row.len(), c, "linhas de tamanho inconsistente");
        }
        let mut data = Vec::with_capacity(r * c);
        for row in rows {
            data.extend_from_slice(row);
        }
        Self {
            rows: r,
            cols: c,
            data,
        }
    }

    /// Constrói a partir de colunas.
    pub fn from_cols(cols: &[Vec<f64>]) -> Self {
        let c = cols.len();
        let r = cols.first().map(|x| x.len()).unwrap_or(0);
        let mut m = Self::zeros(r, c);
        for (j, col) in cols.iter().enumerate() {
            assert_eq!(col.len(), r, "colunas de tamanho inconsistente");
            for (i, v) in col.iter().enumerate() {
                m.data[i * c + j] = *v;
            }
        }
        m
    }

    /// Lê `A[i, j]`.
    #[inline]
    pub fn get(&self, i: usize, j: usize) -> f64 {
        self.data[i * self.cols + j]
    }

    /// Escreve `A[i, j]`.
    #[inline]
    pub fn set(&mut self, i: usize, j: usize, v: f64) {
        self.data[i * self.cols + j] = v;
    }

    /// Linha `i` como slice.
    #[inline]
    pub fn row(&self, i: usize) -> &[f64] {
        &self.data[i * self.cols..(i + 1) * self.cols]
    }

    /// Coluna `j` como vetor próprio.
    pub fn col(&self, j: usize) -> Vec<f64> {
        (0..self.rows).map(|i| self.get(i, j)).collect()
    }

    /// Normal de Frobenius.
    pub fn norm(&self) -> f64 {
        self.data.iter().map(|v| v * v).sum::<f64>().sqrt()
    }

    /// Maior valor absoluto da matriz.
    pub fn max_abs(&self) -> f64 {
        self.data.iter().fold(0.0f64, |acc, v| acc.max(v.abs()))
    }

    /// `A · v`.
    pub fn mul_vec(&self, v: &[f64]) -> Vec<f64> {
        assert_eq!(v.len(), self.cols, "dimensão incompatível em Mat::mul_vec");
        (0..self.rows)
            .map(|i| {
                let row = self.row(i);
                row.iter().zip(v.iter()).map(|(a, b)| a * b).sum()
            })
            .collect()
    }

    /// `A · B` (paralelo por linhas de `A`).
    pub fn mul(&self, other: &Mat) -> Mat {
        assert_eq!(
            self.cols, other.rows,
            "dimensão incompatível em Mat::mul: A.cols != B.rows"
        );
        let cols = other.cols;
        let out: Vec<f64> = (0..self.rows)
            .into_par_iter()
            .flat_map_iter(|i| {
                let a = self.row(i);
                (0..cols).map(move |j| {
                    let mut s = 0.0;
                    for (k, av) in a.iter().enumerate() {
                        s += av * other.data[k * cols + j];
                    }
                    s
                })
            })
            .collect();
        Mat {
            rows: self.rows,
            cols,
            data: out,
        }
    }

    /// Transposta.
    pub fn transpose(&self) -> Mat {
        let mut m = Mat::zeros(self.cols, self.rows);
        for i in 0..self.rows {
            for j in 0..self.cols {
                m.data[j * self.rows + i] = self.data[i * self.cols + j];
            }
        }
        m
    }

    /// `self − other` (mesmas dimensões).
    pub fn sub(&self, other: &Mat) -> Mat {
        assert_eq!(
            (self.rows, self.cols),
            (other.rows, other.cols),
            "dimensão incompatível em Mat::sub"
        );
        Mat {
            rows: self.rows,
            cols: self.cols,
            data: self
                .data
                .iter()
                .zip(other.data.iter())
                .map(|(a, b)| a - b)
                .collect(),
        }
    }

    /// `max |A − B|` (mesmas dimensões).
    pub fn max_abs_diff(&self, other: &Mat) -> f64 {
        assert_eq!(
            (self.rows, self.cols),
            (other.rows, other.cols),
            "dimensão incompatível em Mat::max_abs_diff"
        );
        self.data
            .iter()
            .zip(other.data.iter())
            .fold(0.0f64, |acc, (a, b)| acc.max((a - b).abs()))
    }

    /// Desvio de ortogonalidade `max |AᵀA − I|` para `A` quadrada.
    ///
    /// Calcula apenas o triângulo superior (a matriz é simétrica em teoria) e
    /// paraleliza por linha de `Aᵀ`, que é o produto dominante do contrato.
    pub fn gram_identity_deviation(&self) -> f64 {
        assert_eq!(
            self.rows, self.cols,
            "gram_identity_deviation exige matriz quadrada"
        );
        let n = self.rows;
        let maxv: f64 = (0..n)
            .into_par_iter()
            .map(|i| {
                let mut local = 0.0f64;
                for j in i..n {
                    // (AᵀA)[i,j] = Σ_k A[k,i]·A[k,j] — colunas i e j.
                    let mut dot = 0.0;
                    for k in 0..n {
                        dot += self.data[k * n + i] * self.data[k * n + j];
                    }
                    let target = if i == j { 1.0 } else { 0.0 };
                    local = local.max((dot - target).abs());
                }
                local
            })
            .reduce(|| 0.0, f64::max);
        maxv
    }

    /// Colunas como linhas de uma nova matriz (`Aᵀ` sem ambiguidade de layout).
    pub fn columns_as_rows(&self) -> Mat {
        self.transpose()
    }
}

/// Produto interno.
pub fn dot(a: &[f64], b: &[f64]) -> f64 {
    debug_assert_eq!(a.len(), b.len());
    a.iter().zip(b.iter()).map(|(x, y)| x * y).sum()
}

/// Normal euclidiana.
pub fn norm(a: &[f64]) -> f64 {
    dot(a, a).sqrt()
}

/// Normaliza; devolve o vetor original (cópia) quando a norma é ~0.
pub fn normalize(a: &[f64]) -> Vec<f64> {
    let n = norm(a);
    if n <= 1e-12 {
        return a.to_vec();
    }
    a.iter().map(|v| v / n).collect()
}

/// `max |a − b|` entre vetores de mesmo tamanho.
pub fn max_abs_diff(a: &[f64], b: &[f64]) -> f64 {
    debug_assert_eq!(a.len(), b.len());
    a.iter()
        .zip(b.iter())
        .fold(0.0f64, |acc, (x, y)| acc.max((x - y).abs()))
}

/// Fatoração QR por refletoras de Householder.
///
/// `full_q` escolhe a convenção:
/// - `true`: `A` quadrada → `Q` é `n × n`, `R` é `n × n` triangular superior;
/// - `false`: `A` alta `m × n` (`m ≥ n`) → `Q` é `m × n` com colunas
///   ortonormais (QR reduzida), `R` é `n × n`.
///
/// Devolve `(Q, R)` com `A = Q · R` a menos de ruído de arredondamento.
fn householder(a: &Mat, full_q: bool) -> (Mat, Mat) {
    let m = a.rows;
    let n = a.cols;
    let mut r = a.clone();
    let qcols = if full_q { m } else { n };

    // Passo 1: refletoras H_k = I − beta·v·vᵀ sobre R (aplicadas à esquerda).
    let mut reflectors: Vec<(usize, Vec<f64>, f64)> = Vec::with_capacity(n);
    for k in 0..n.min(m) {
        let len = m - k;
        let mut v: Vec<f64> = (0..len).map(|i| r.get(k + i, k)).collect();
        let vnorm = norm(&v);
        if vnorm == 0.0 {
            continue;
        }
        // alpha = -sign(v0)·||v||; v0 -= alpha  → refletora anula a cauda.
        let alpha = if v[0] >= 0.0 { -vnorm } else { vnorm };
        v[0] -= alpha;
        let vnorm2 = dot(&v, &v);
        if vnorm2 <= 0.0 {
            continue;
        }
        let beta = 2.0 / vnorm2;
        for j in k..n {
            let d: f64 = (0..len).map(|i| v[i] * r.get(k + i, j)).sum();
            let f = beta * d;
            for i in 0..len {
                let cur = r.get(k + i, j);
                r.set(k + i, j, cur - f * v[i]);
            }
        }
        reflectors.push((k, v, beta));
    }

    // Passo 2: Q = H_1·H_2···H_last·I, aplicando as refletoras em ordem reversa
    // à esquerda de uma matriz identidade m × qcols.
    let mut q = Mat::zeros(m, qcols);
    for i in 0..qcols.min(m) {
        q.set(i, i, 1.0);
    }
    for (k, v, beta) in reflectors.iter().rev() {
        let len = v.len();
        for j in 0..qcols {
            let d: f64 = (0..len).map(|i| v[i] * q.get(k + i, j)).sum();
            let f = beta * d;
            for i in 0..len {
                let cur = q.get(k + i, j);
                q.set(k + i, j, cur - f * v[i]);
            }
        }
    }

    // Limpa a parte estritamente inferior de R (ruído numérico).
    for i in 0..r.rows {
        for j in 0..r.cols.min(i) {
            r.set(i, j, 0.0);
        }
    }
    (q, r)
}

/// QR quadrada (`Q` é `n × n`).
pub fn qr_square(a: &Mat) -> (Mat, Mat) {
    assert_eq!(a.rows, a.cols, "qr_square exige matriz quadrada");
    householder(a, true)
}

/// QR reduzida para matriz alta `m × n` (`m ≥ n`).
pub fn qr_reduced(a: &Mat) -> (Mat, Mat) {
    assert!(a.rows >= a.cols, "qr_reduced exige m ≥ n");
    householder(a, false)
}

/// Sorteia `n` normais padrão determinísticas a partir do RNG (Box–Muller).
pub fn normal_vector(rng: &mut impl RngCore, n: usize) -> Vec<f64> {
    let mut out = Vec::with_capacity(n);
    let two_pi = std::f64::consts::TAU;
    while out.len() < n {
        // u1 ∈ (0, 1], u2 ∈ [0, 1) — mesma parametrização de Box–Muller.
        let u1 = ((rng.next_u64() >> 11) as f64 + 1.0) / ((1u64 << 53) as f64);
        let u2 = ((rng.next_u64() >> 11) as f64) / ((1u64 << 53) as f64);
        let r = (-2.0 * u1.ln()).sqrt();
        out.push(r * (two_pi * u2).cos());
        if out.len() < n {
            out.push(r * (two_pi * u2).sin());
        }
    }
    out
}

/// Semente de RNG determinística a partir de `u64` (sem RNG global).
pub fn rng_from_seed(seed: u64) -> ChaCha20Rng {
    ChaCha20Rng::seed_from_u64(seed)
}

/// Matriz gaussiana `dim × dim` determinística a partir de `seed`.
pub fn gaussian_matrix(dim: usize, seed: u64) -> Mat {
    let mut rng = rng_from_seed(seed);
    let mut m = Mat::zeros(dim, dim);
    for i in 0..dim {
        let row = normal_vector(&mut rng, dim);
        for (j, v) in row.iter().enumerate() {
            m.set(i, j, *v);
        }
    }
    m
}

/// Matriz ortogonal determinística `dim × dim` (referência `seed_matrix`).
///
/// Equivalente algébrico de `numpy.random.default_rng(seed).normal` + `qr`:
/// `W = Q · diag(sign(diag(R)))`, com `WᵀW = I` a `~1e-15`.
pub fn seed_matrix(dim: usize, seed: u64) -> Mat {
    let a = gaussian_matrix(dim, seed);
    let (mut q, r) = qr_square(&a);
    for k in 0..dim {
        let d = r.get(k, k);
        let sign = if d >= 0.0 { 1.0 } else { -1.0 };
        for i in 0..dim {
            let cur = q.get(i, k);
            q.set(i, k, cur * sign);
        }
    }
    q
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qr_square_is_orthogonal_and_reconstructs() {
        let a = gaussian_matrix(16, 7);
        let (q, r) = qr_square(&a);
        assert!(q.gram_identity_deviation() < 1e-12, "Q não ortogonal");
        // A = Q R
        let qr = q.mul(&r);
        assert!(qr.max_abs_diff(&a) < 1e-12, "A != QR");
        // R triangular superior.
        for i in 0..r.rows {
            for j in 0..i {
                assert_eq!(r.get(i, j), 0.0);
            }
        }
    }

    #[test]
    fn qr_reduced_tall_matches_gram_schmidt() {
        let m = 24;
        let n = 7;
        let a = gaussian_matrix(m, 11);
        // Recorta para m × n (cada coluna é uma coluna de A).
        let tall = Mat::from_cols(&(0..n).map(|j| a.col(j)).collect::<Vec<_>>());
        let (q, _r) = qr_reduced(&tall);
        assert_eq!((q.rows, q.cols), (m, n));

        // Referência independente: Gram–Schmidt modificado.
        let mut refq = Mat::zeros(m, n);
        for j in 0..n {
            let mut v = tall.col(j);
            for k in 0..j {
                let qk = refq.col(k);
                let d = dot(&qk, &v);
                for i in 0..m {
                    v[i] -= d * qk[i];
                }
            }
            let nv = norm(&v);
            assert!(nv > 1e-9);
            for i in 0..m {
                refq.set(i, j, v[i] / nv);
            }
        }
        for j in 0..n {
            let a = q.col(j);
            let b = refq.col(j);
            let d = dot(&a, &b);
            assert!((d.abs() - 1.0).abs() < 1e-9, "coluna {j} não é ±a mesma: {d}");
            let sign = if d < 0.0 { -1.0 } else { 1.0 };
            let diff: Vec<f64> = a.iter().zip(b.iter()).map(|(x, y)| x - sign * y).collect();
            assert!(norm(&diff) < 1e-9, "coluna {j} divergente: {}", norm(&diff));
        }
        assert!(q.transpose().mul(&q).max_abs_diff(&Mat::identity(n)) < 1e-12);
    }

    #[test]
    fn seed_matrix_is_deterministic_and_orthogonal() {
        let w1 = seed_matrix(40, 0x2026_1102);
        let w2 = seed_matrix(40, 0x2026_1102);
        assert_eq!(w1.data, w2.data, "seed_matrix não é determinística");
        assert!(w1.gram_identity_deviation() < 1e-12);
        let w3 = seed_matrix(40, 0x2026_1103);
        assert_ne!(w1.data, w3.data);
    }

    #[test]
    fn gram_deviation_detects_non_orthogonality() {
        // A = I com A[0,1] = 0.5  ⇒  AᵀA = [[1,0.5],[0.5,1.25]] ⇒ max|AᵀA−I| = 0.5.
        let mut a = Mat::identity(3);
        a.set(0, 1, 0.5);
        assert!((a.gram_identity_deviation() - 0.5).abs() < 1e-12);
    }
}
