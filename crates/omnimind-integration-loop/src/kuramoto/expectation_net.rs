// SPDX-License-Identifier: CC-BY-NC-ND-4.0
// See LICENSE for additional ethical restrictions (non-military, non-governmental, no derivatives).
//! Expectation Module em Rust (FASE B, 2026-08-31) — pure-Rust port of
//! `src/kernel/expectation_rs/src/lib.rs` with the PyO3 cdylib surface
//! stripped. The network is a deterministic 3-layer MLP
//! (embedding 256 → hidden 128 → hidden 128 → embedding 256) initialized with
//! fixed-seed Xavier-uniform weights.

use ndarray::{Array1, Array2};

/// Pesos da rede (3 camadas Linear). Inicializados com Xavier uniforme
/// determinístico (seed fixa) — mesma distribuição do torch Linear default.
pub struct ExpectationNet {
    // Linear(256 -> 128)
    w1: Array2<f32>,
    b1: Array1<f32>,
    // Linear(128 -> 128)
    w2: Array2<f32>,
    b2: Array1<f32>,
    // Linear(128 -> 256)
    w3: Array2<f32>,
    b3: Array1<f32>,
}

impl ExpectationNet {
    pub fn new(embedding_dim: usize, hidden_dim: usize) -> Self {
        // Xavier uniforme: U(-sqrt(6/(fan_in+fan_out)), sqrt(6/(fan_in+fan_out)))
        let mut rng = XorShift64::new(42);
        let xavier =
            |fan_in: usize, fan_out: usize| -> f32 { (6.0f32 / (fan_in + fan_out) as f32).sqrt() };

        let limit1 = xavier(embedding_dim, hidden_dim);
        let w1 = Array2::from_shape_fn((hidden_dim, embedding_dim), |_| {
            rng.uniform(-limit1, limit1)
        });
        let b1 = Array1::zeros(hidden_dim);

        let limit2 = xavier(hidden_dim, hidden_dim);
        let w2 = Array2::from_shape_fn((hidden_dim, hidden_dim), |_| rng.uniform(-limit2, limit2));
        let b2 = Array1::zeros(hidden_dim);

        let limit3 = xavier(hidden_dim, embedding_dim);
        let w3 = Array2::from_shape_fn((embedding_dim, hidden_dim), |_| {
            rng.uniform(-limit3, limit3)
        });
        let b3 = Array1::zeros(embedding_dim);

        Self {
            w1,
            b1,
            w2,
            b2,
            w3,
            b3,
        }
    }

    /// Forward: embedding → ReLU(w1·x+b1) → ReLU(w2·h+b2) → w3·h+b3
    pub fn forward(&self, x: &Array1<f32>) -> Array1<f32> {
        let h1 = relu(&(&self.w1.dot(x) + &self.b1));
        let h2 = relu(&(&self.w2.dot(&h1) + &self.b2));
        &self.w3.dot(&h2) + &self.b3
    }

    /// Convenience slice interface (`predict` parity).
    pub fn predict(&self, embedding: &[f32]) -> Vec<f32> {
        let x = Array1::from(embedding.to_vec());
        self.forward(&x).into_raw_vec()
    }

    /// Builds a net from explicit weights (returns None on shape mismatch).
    #[allow(clippy::too_many_arguments)]
    pub fn from_weights(
        w1: Vec<f32>,
        b1: Vec<f32>,
        w2: Vec<f32>,
        b2: Vec<f32>,
        w3: Vec<f32>,
        b3: Vec<f32>,
        embedding_dim: usize,
        hidden_dim: usize,
    ) -> Option<Self> {
        Some(Self {
            w1: Array2::from_shape_vec((hidden_dim, embedding_dim), w1).ok()?,
            b1: Array1::from(b1),
            w2: Array2::from_shape_vec((hidden_dim, hidden_dim), w2).ok()?,
            b2: Array1::from(b2),
            w3: Array2::from_shape_vec((embedding_dim, hidden_dim), w3).ok()?,
            b3: Array1::from(b3),
        })
    }
}

fn relu(v: &Array1<f32>) -> Array1<f32> {
    v.mapv(|x| if x > 0.0 { x } else { 0.0 })
}

/// PRNG determinístico simples (Xorshift) — seed fixa para paridade.
struct XorShift64 {
    state: u64,
}

impl XorShift64 {
    fn new(seed: u64) -> Self {
        Self { state: seed.max(1) }
    }
    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }
    fn uniform(&mut self, lo: f32, hi: f32) -> f32 {
        let r = (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32; // [0,1)
        lo + r * (hi - lo)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_forward_deterministic_dims() {
        let net = ExpectationNet::new(256, 128);
        let x = vec![0.1f32; 256];
        let a = net.predict(&x);
        let b = net.predict(&x);
        assert_eq!(a.len(), 256);
        assert_eq!(a, b);
    }
}
