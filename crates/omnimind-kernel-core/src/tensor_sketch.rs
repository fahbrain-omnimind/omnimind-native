// SPDX-License-Identifier: Apache-2.0
//! Pure-Rust Holographic Tensor Sketching (8192D) via Radix-2 Cooley-Tukey FFT.
//!
//! Native Rust port of `src/consciousness/freud10d/sketching.py` (`TensorSketcher`),
//! projecting the 4th-order tensor product of Dodecatíade scales (`d13`, `d15`, `d27`, `q19`)
//! into an 8192-dimensional holographic perception vector via Count Sketch + circular
//! convolution (`S = IFFT(FFT(S1) * FFT(S2) * FFT(S3) * FFT(S4))`).

use std::f64::consts::PI;

pub const SKETCH_DIM: usize = 8192; // 2^13
pub const SKETCH_SEED: u64 = 42;

#[derive(Debug, Clone, Copy, Default)]
struct Complex64 {
    re: f64,
    im: f64,
}

impl Complex64 {
    #[inline]
    fn mul(self, rhs: Self) -> Self {
        Self {
            re: self.re * rhs.re - self.im * rhs.im,
            im: self.re * rhs.im + self.im * rhs.re,
        }
    }
}

/// Deterministic SplitMix64 PRNG (seed=42 parity for reproducible sketch hash tables).
struct SplitMix64(u64);

impl SplitMix64 {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
}

/// In-place iterative radix-2 Cooley-Tukey FFT/IFFT for power-of-two lengths (N = 8192).
fn fft_inplace(buf: &mut [Complex64], inverse: bool) {
    let n = buf.len();
    debug_assert!(n.is_power_of_two());

    // Bit-reversal permutation
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while (j & bit) != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            buf.swap(i, j);
        }
    }

    let sign = if inverse { 1.0 } else { -1.0 };
    let mut len = 2usize;
    while len <= n {
        let half = len >> 1;
        let angle = sign * 2.0 * PI / (len as f64);
        let wlen = Complex64 {
            re: angle.cos(),
            im: angle.sin(),
        };
        for start in (0..n).step_by(len) {
            let mut w = Complex64 { re: 1.0, im: 0.0 };
            for k in 0..half {
                let u = buf[start + k];
                let v = buf[start + k + half].mul(w);
                buf[start + k] = Complex64 {
                    re: u.re + v.re,
                    im: u.im + v.im,
                };
                buf[start + k + half] = Complex64 {
                    re: u.re - v.re,
                    im: u.im - v.im,
                };
                w = w.mul(wlen);
            }
        }
        len <<= 1;
    }

    if inverse {
        let inv_n = 1.0 / (n as f64);
        for c in buf.iter_mut() {
            c.re *= inv_n;
            c.im *= inv_n;
        }
    }
}

#[derive(Debug, Clone)]
struct ScaleTable {
    expected_dim: usize,
    hashes: Vec<usize>,
    signs: Vec<f32>,
}

impl ScaleTable {
    fn new(expected_dim: usize, rng: &mut SplitMix64) -> Self {
        let mut hashes = Vec::with_capacity(expected_dim);
        let mut signs = Vec::with_capacity(expected_dim);
        for _ in 0..expected_dim {
            hashes.push((rng.next_u64() as usize) % SKETCH_DIM);
            let sign = if (rng.next_u64() & 1) == 0 { -1.0 } else { 1.0 };
            signs.push(sign);
        }
        Self {
            expected_dim,
            hashes,
            signs,
        }
    }

    fn sketch(&self, input: Option<&[f32]>) -> Vec<f32> {
        let mut out = vec![0.0f32; SKETCH_DIM];
        match input {
            None | Some([]) => {
                // Absence field matching Python `TensorSketcher`: delta + mild background.
                out[0] = 1.0;
                for slot in &mut out[1..] {
                    *slot = 0.01;
                }
            }
            Some(vals) => {
                let n = vals.len().min(self.expected_dim);
                for i in 0..n {
                    let v = vals[i];
                    if v.is_finite() {
                        out[self.hashes[i]] += self.signs[i] * v;
                    }
                }
            }
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TensorSketchSummary {
    pub dim: usize,
    pub l2_norm: f64,
    pub mean: f64,
    pub abs_max: f64,
    pub ipr: f64,
    pub active_scales: usize,
}

#[derive(Debug, Clone)]
pub struct TensorSketcher8192 {
    d13: ScaleTable,
    d15: ScaleTable,
    d27: ScaleTable,
    q19: ScaleTable,
}

impl Default for TensorSketcher8192 {
    fn default() -> Self {
        Self::new(SKETCH_SEED)
    }
}

impl TensorSketcher8192 {
    pub fn new(seed: u64) -> Self {
        let mut rng = SplitMix64(seed);
        Self {
            d13: ScaleTable::new(13, &mut rng),
            d15: ScaleTable::new(15, &mut rng),
            d27: ScaleTable::new(27, &mut rng),
            q19: ScaleTable::new(19, &mut rng),
        }
    }

    /// Circular convolution of `d13`, `d15`, `d27`, `q19` into `SKETCH_DIM` (8192) floats.
    pub fn compress_dodecatiad(
        &self,
        d13: Option<&[f32]>,
        d15: Option<&[f32]>,
        d27: Option<&[f32]>,
        q19: Option<&[f32]>,
    ) -> Vec<f32> {
        let s1 = self.d13.sketch(d13);
        let s2 = self.d15.sketch(d15);
        let s3 = self.d27.sketch(d27);
        let s4 = self.q19.sketch(q19);

        let to_fft = |s: &[f32]| -> Vec<Complex64> {
            let mut buf: Vec<Complex64> = s
                .iter()
                .map(|&v| Complex64 {
                    re: f64::from(v),
                    im: 0.0,
                })
                .collect();
            fft_inplace(&mut buf, false);
            buf
        };

        let f1 = to_fft(&s1);
        let f2 = to_fft(&s2);
        let f3 = to_fft(&s3);
        let f4 = to_fft(&s4);

        let mut prod = Vec::with_capacity(SKETCH_DIM);
        for i in 0..SKETCH_DIM {
            prod.push(f1[i].mul(f2[i]).mul(f3[i]).mul(f4[i]));
        }
        fft_inplace(&mut prod, true);

        prod.into_iter().map(|c| c.re as f32).collect()
    }

    pub fn summarize(
        perception: &[f32],
        d13: Option<&[f32]>,
        d15: Option<&[f32]>,
        d27: Option<&[f32]>,
        q19: Option<&[f32]>,
    ) -> TensorSketchSummary {
        let active_scales = [d13, d15, d27, q19]
            .into_iter()
            .filter(|opt| opt.is_some_and(|s| !s.is_empty()))
            .count();

        let mut sum = 0.0f64;
        let mut l2_sq = 0.0f64;
        let mut l4_sum = 0.0f64;
        let mut abs_max = 0.0f64;
        for &v in perception {
            let vf = f64::from(v);
            if vf.is_finite() {
                sum += vf;
                let v2 = vf * vf;
                l2_sq += v2;
                l4_sum += v2 * v2;
                let av = vf.abs();
                if av > abs_max {
                    abs_max = av;
                }
            }
        }
        let n = perception.len().max(1) as f64;
        let ipr = if l2_sq > 0.0 {
            l4_sum / (l2_sq * l2_sq)
        } else {
            0.0
        };
        TensorSketchSummary {
            dim: perception.len(),
            l2_norm: l2_sq.sqrt(),
            mean: sum / n,
            abs_max,
            ipr,
            active_scales,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fft_roundtrip_is_accurate_at_8192() {
        let mut buf: Vec<Complex64> = (0..SKETCH_DIM)
            .map(|i| Complex64 {
                re: ((i as f64) * 0.013).sin() + 0.25 * ((i as f64) * 0.07).cos(),
                im: 0.0,
            })
            .collect();
        let orig = buf.clone();
        fft_inplace(&mut buf, false);
        fft_inplace(&mut buf, true);
        let max_err = orig
            .iter()
            .zip(buf.iter())
            .map(|(a, b)| (a.re - b.re).abs().max((a.im - b.im).abs()))
            .fold(0.0f64, f64::max);
        assert!(max_err < 1e-11, "max FFT roundtrip error: {max_err}");
    }

    #[test]
    fn compress_dodecatiad_is_deterministic_and_sensitive_to_cross_terms() {
        let sketcher = TensorSketcher8192::default();
        let d13 = vec![0.4f32; 13];
        let d15 = vec![0.3f32; 15];
        let mut q19 = vec![0.2f32; 19];

        let p1 = sketcher.compress_dodecatiad(Some(&d13), Some(&d15), None, Some(&q19));
        let p2 = sketcher.compress_dodecatiad(Some(&d13), Some(&d15), None, Some(&q19));
        assert_eq!(p1.len(), SKETCH_DIM);
        assert_eq!(p1, p2);
        assert!(p1.iter().all(|v| v.is_finite()));

        q19[7] = 0.95;
        let p3 = sketcher.compress_dodecatiad(Some(&d13), Some(&d15), None, Some(&q19));
        assert_ne!(p1, p3);

        let sum = TensorSketcher8192::summarize(&p3, Some(&d13), Some(&d15), None, Some(&q19));
        assert_eq!(sum.dim, SKETCH_DIM);
        assert_eq!(sum.active_scales, 3);
        assert!(sum.l2_norm > 0.0);
        assert!(sum.ipr > 0.0 && sum.ipr <= 1.0);
    }
}
