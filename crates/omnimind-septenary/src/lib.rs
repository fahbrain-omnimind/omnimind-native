// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `omnimind-septenary`: Pure-Rust `SeptenaryNavigator` (3+4=7 qutrit RSI + ququart Thermo)
//! with `SharedWorkspace` membrane projection and ternary shadow encoding.
//!
//! Módulos de runtime (onda 2):
//! - [`telemetry`]: leitura real da máquina (`/proc`, `nvidia-smi`).
//! - [`snapshot`]: partições Parquet por ciclo.
//! - [`service`]: `omnimind-septenary-service` (CLI, SQLite WAL, métricas).

pub mod service;
pub mod snapshot;
pub mod snapshot_impl;
pub use omnimind_telemetry::telemetry;

use omnimind_ternary::{encode_trits_to_f32, Trit};

/// Minimal `complex128` (`f64` real + imag) avoiding external dependency overhead.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct C64 {
    pub re: f64,
    pub im: f64,
}

impl C64 {
    #[inline]
    pub const fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    #[inline]
    pub fn norm_sq(self) -> f64 {
        self.re * self.re + self.im * self.im
    }

    #[inline]
    pub fn abs(self) -> f64 {
        self.norm_sq().sqrt()
    }

    #[inline]
    pub fn scale(self, s: f64) -> Self {
        Self {
            re: self.re * s,
            im: self.im * s,
        }
    }

    /// Inherent `add` mirrors the Python complex API; the type intentionally does
    /// not implement `std::ops::Add` to avoid changing the public call surface.
    #[allow(clippy::should_implement_trait)]
    #[inline]
    pub fn add(self, rhs: Self) -> Self {
        Self {
            re: self.re + rhs.re,
            im: self.im + rhs.im,
        }
    }
}

/// Policy action selected by measuring the 4-level thermodynamic ququart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeptenaryAction {
    WaitForInput,
    ImaginaryReverie,
    SymbolicArticulation,
    DissipateTrauma,
}

impl SeptenaryAction {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::WaitForInput => "WAIT_FOR_INPUT",
            Self::ImaginaryReverie => "IMAGINARY_REVERIE",
            Self::SymbolicArticulation => "SYMBOLIC_ARTICULATION",
            Self::DissipateTrauma => "DISSIPATE_TRAUMA",
        }
    }
}

/// Cycle classification matching `SeptenaryNavigator.run_cycle`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CycleType {
    Micro,
    Meso,
    Macro,
}

/// Outcome of a single 7-step septenary cycle.
#[derive(Debug, Clone, PartialEq)]
pub struct SeptenaryCycleResult {
    pub cycle: u64,
    pub cycle_type: CycleType,
    pub action: SeptenaryAction,
    pub rsi_abs: [f64; 3],
    pub thermo_abs: [f64; 4],
}

/// Pure-Rust `SeptenaryNavigator` (parity with `src/quantum/consciousness/septenary_logic.py`).
#[derive(Debug, Clone)]
pub struct SeptenaryNavigator {
    pub cycle_count: u64,
    pub rsi_state: [C64; 3],
    pub thermo_state: [C64; 4],
    rng_state: u64,
}

impl Default for SeptenaryNavigator {
    fn default() -> Self {
        Self::new(0x5E97_E4A2_1337_CAFE)
    }
}

impl SeptenaryNavigator {
    /// Creates a new `SeptenaryNavigator` with symbolic RSI dominance and basal Thermo dominance.
    pub fn new(seed: u64) -> Self {
        let mut nav = Self {
            cycle_count: 0,
            rsi_state: [C64::new(0.1, 0.0), C64::new(0.8, 0.0), C64::new(0.1, 0.0)],
            thermo_state: [
                C64::new(0.9, 0.0),
                C64::new(0.1, 0.0),
                C64::new(0.0, 0.0),
                C64::new(0.0, 0.0),
            ],
            rng_state: if seed == 0 { 1 } else { seed },
        };
        normalize_slice(&mut nav.rsi_state);
        normalize_slice(&mut nav.thermo_state);
        nav
    }

    /// 1. Encodes `input_signal` into Real (0) and Imaginary (2) RSI amplitudes.
    pub fn step_1_encode_rsi(&mut self, input_signal: f64) {
        self.rsi_state[0].re += input_signal * 0.5;
        self.rsi_state[2].re += input_signal * 0.2;
        normalize_slice(&mut self.rsi_state);
    }

    /// 2. Projects onto the Symbolic subspace (`diag(0.1, 1.0, 0.1)`).
    pub fn step_2_project_symbolic(&mut self) {
        self.rsi_state[0] = self.rsi_state[0].scale(0.1);
        self.rsi_state[2] = self.rsi_state[2].scale(0.1);
        normalize_slice(&mut self.rsi_state);
    }

    /// 3. Rotates Symbolic (1) and Imaginary (2) by `theta = 0.2` rad.
    pub fn step_3_activate_imaginary(&mut self) {
        const THETA: f64 = 0.2;
        let (s, c) = THETA.sin_cos();
        let s1 = self.rsi_state[1];
        let s2 = self.rsi_state[2];
        self.rsi_state[1] = s1.scale(c).add(s2.scale(-s));
        self.rsi_state[2] = s1.scale(s).add(s2.scale(c));
    }

    /// 4. Couples RSI tension (`|R| + |I|`) into the 4-level thermodynamic ququart.
    pub fn step_4_couple_thermo(&mut self) {
        let tension = self.rsi_state[0].abs() + self.rsi_state[2].abs();
        let shift = tension * 0.5;
        let keep = 1.0 - shift;
        let prev = self.thermo_state;
        self.thermo_state[0] = prev[0].scale(keep);
        self.thermo_state[1] = prev[1].scale(keep).add(prev[0].scale(shift));
        self.thermo_state[2] = prev[2].scale(keep).add(prev[1].scale(shift));
        self.thermo_state[3] = prev[3].scale(keep).add(prev[2].scale(shift));
        normalize_slice(&mut self.thermo_state);
    }

    /// 5. Samples policy action from Born probabilities `|thermo_state|^2` using uniform draw `u in [0, 1)`.
    pub fn step_5_select_policy_with_draw(&self, u: f64) -> SeptenaryAction {
        let mut probs = [0.0f64; 4];
        let mut sum = 0.0;
        for (i, c) in self.thermo_state.iter().enumerate() {
            let p = c.norm_sq();
            probs[i] = p;
            sum += p;
        }
        if sum <= 0.0 {
            return SeptenaryAction::WaitForInput;
        }
        let target = u.clamp(0.0, 0.999_999_999_999) * sum;
        let mut cdf = 0.0;
        let mut level = 3;
        for (i, &p) in probs.iter().enumerate() {
            cdf += p;
            if target < cdf {
                level = i;
                break;
            }
        }
        match level {
            3 => SeptenaryAction::DissipateTrauma,
            2 => SeptenaryAction::SymbolicArticulation,
            1 => SeptenaryAction::ImaginaryReverie,
            _ => SeptenaryAction::WaitForInput,
        }
    }

    /// 6. Dampens Real component when `DissipateTrauma` is selected.
    pub fn step_6_update_desire(&mut self, action: SeptenaryAction) {
        if action == SeptenaryAction::DissipateTrauma {
            self.rsi_state[0] = self.rsi_state[0].scale(0.5);
            normalize_slice(&mut self.rsi_state);
        }
    }

    /// 7. Decoherence decay towards Symbolic (RSI) and Basal (Thermo) attractors.
    pub fn step_7_dissipate(&mut self) {
        const DECAY_RSI: [f64; 3] = [0.9, 1.0, 0.9];
        const DECAY_THERMO: [f64; 4] = [1.0, 0.8, 0.6, 0.4];
        for (c, d) in self.rsi_state.iter_mut().zip(DECAY_RSI) {
            *c = c.scale(d);
        }
        for (c, d) in self.thermo_state.iter_mut().zip(DECAY_THERMO) {
            *c = c.scale(d);
        }
        normalize_slice(&mut self.rsi_state);
        normalize_slice(&mut self.thermo_state);
    }

    /// Executes one full 7-step cycle using internal xorshift64 PRNG.
    pub fn run_cycle(&mut self, input_signal: f64) -> SeptenaryCycleResult {
        let u = self.next_unit_f64();
        self.run_cycle_with_draw(input_signal, u)
    }

    /// Deterministic cycle execution with caller-provided uniform draw `u in [0, 1)`.
    pub fn run_cycle_with_draw(&mut self, input_signal: f64, u: f64) -> SeptenaryCycleResult {
        self.cycle_count += 1;

        self.step_1_encode_rsi(input_signal);
        self.step_2_project_symbolic();
        self.step_3_activate_imaginary();
        self.step_4_couple_thermo();
        let action = self.step_5_select_policy_with_draw(u);
        self.step_6_update_desire(action);
        self.step_7_dissipate();

        let cycle_type = if self.cycle_count.is_multiple_of(21) {
            self.rsi_state = [C64::new(0.1, 0.0), C64::new(0.8, 0.0), C64::new(0.1, 0.0)];
            normalize_slice(&mut self.rsi_state);
            CycleType::Macro
        } else if self.cycle_count.is_multiple_of(14) {
            CycleType::Meso
        } else {
            CycleType::Micro
        };

        SeptenaryCycleResult {
            cycle: self.cycle_count,
            cycle_type,
            action,
            rsi_abs: [
                self.rsi_state[0].abs(),
                self.rsi_state[1].abs(),
                self.rsi_state[2].abs(),
            ],
            thermo_abs: [
                self.thermo_state[0].abs(),
                self.thermo_state[1].abs(),
                self.thermo_state[2].abs(),
                self.thermo_state[3].abs(),
            ],
        }
    }

    /// Projects the 3+4=7 amplitudes into a `float32[target_dim]` membrane vector
    /// for `SharedWorkspace.write_module_state`.
    pub fn to_membrane_embedding(&self, target_dim: usize) -> Vec<f32> {
        let mut out = vec![0.0f32; target_dim];
        let raw = [
            self.rsi_state[0].abs() as f32,
            self.rsi_state[1].abs() as f32,
            self.rsi_state[2].abs() as f32,
            self.thermo_state[0].abs() as f32,
            self.thermo_state[1].abs() as f32,
            self.thermo_state[2].abs() as f32,
            self.thermo_state[3].abs() as f32,
        ];
        let n = raw.len().min(target_dim);
        out[..n].copy_from_slice(&raw[..n]);
        out
    }

    /// Shadow non-binary projection: quantizes the 7 septenary amplitudes relative to
    /// uniform baseline (`1/sqrt(3)` for RSI, `1/2` for Thermo) into `Trit`s (`{-1, 0, +1}`).
    pub fn to_ternary_shadow(&self, deadzone: f64) -> [Trit; 7] {
        let rsi_base = 1.0 / 3.0f64.sqrt();
        let thermo_base = 0.5f64;
        let quant = |val: f64, base: f64| -> Trit {
            let delta = val - base;
            if delta > deadzone {
                Trit::Pos
            } else if delta < -deadzone {
                Trit::Neg
            } else {
                Trit::Zero
            }
        };
        [
            quant(self.rsi_state[0].abs(), rsi_base),
            quant(self.rsi_state[1].abs(), rsi_base),
            quant(self.rsi_state[2].abs(), rsi_base),
            quant(self.thermo_state[0].abs(), thermo_base),
            quant(self.thermo_state[1].abs(), thermo_base),
            quant(self.thermo_state[2].abs(), thermo_base),
            quant(self.thermo_state[3].abs(), thermo_base),
        ]
    }

    /// Encodes the ternary shadow state into a normalized `float32[target_dim]` embedding.
    pub fn to_ternary_membrane(&self, target_dim: usize, deadzone: f64) -> Vec<f32> {
        let shadow = self.to_ternary_shadow(deadzone);
        encode_trits_to_f32(&shadow, target_dim, true)
    }

    fn next_unit_f64(&mut self) -> f64 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng_state = x;
        (x >> 11) as f64 / ((1u64 << 53) as f64)
    }
}

/// Vectorized batch `ParallelSeptenaryNavigator` (`batch_size` parallel `3+4=7` units).
#[derive(Debug, Clone)]
pub struct ParallelSeptenaryNavigator {
    pub units: Vec<SeptenaryNavigator>,
}

impl ParallelSeptenaryNavigator {
    /// Creates `batch_size` parallel septenary units with distinct deterministic seeds.
    pub fn new(batch_size: usize, base_seed: u64) -> Self {
        let units = (0..batch_size)
            .map(|i| SeptenaryNavigator::new(base_seed.wrapping_add((i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)) | 1))
            .collect();
        Self { units }
    }

    pub fn batch_size(&self) -> usize {
        self.units.len()
    }

    /// Runs one full 7-step cycle across all `batch_size` units without Python loops.
    pub fn run_parallel_cycle(&mut self, input_signals: &[f64]) -> Vec<SeptenaryCycleResult> {
        self.units
            .iter_mut()
            .enumerate()
            .map(|(i, unit)| {
                let sig = input_signals.get(i).copied().unwrap_or(0.0);
                unit.run_cycle(sig)
            })
            .collect()
    }

    /// Projects all units into a flat `batch_size * target_dim` `f32` matrix.
    pub fn to_membrane_batch(&self, target_dim: usize) -> Vec<f32> {
        let mut out = Vec::with_capacity(self.units.len() * target_dim);
        for unit in &self.units {
            out.extend(unit.to_membrane_embedding(target_dim));
        }
        out
    }
}

fn normalize_slice(vec: &mut [C64]) {
    let norm_sq: f64 = vec.iter().map(|c| c.norm_sq()).sum();
    if norm_sq > 0.0 {
        let inv = 1.0 / norm_sq.sqrt();
        for c in vec.iter_mut() {
            *c = c.scale(inv);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_septenary_cycle_normalization_and_macro_reset() {
        let mut nav = SeptenaryNavigator::default();
        for i in 1..=21 {
            let res = nav.run_cycle_with_draw(0.25, 0.1);
            let rsi_norm_sq: f64 = res.rsi_abs.iter().map(|x| x * x).sum();
            let thermo_norm_sq: f64 = res.thermo_abs.iter().map(|x| x * x).sum();
            assert!((rsi_norm_sq - 1.0).abs() < 1e-12);
            assert!((thermo_norm_sq - 1.0).abs() < 1e-12);
            if i == 14 {
                assert_eq!(res.cycle_type, CycleType::Meso);
            } else if i == 21 {
                assert_eq!(res.cycle_type, CycleType::Macro);
            } else {
                assert_eq!(res.cycle_type, CycleType::Micro);
            }
        }
    }

    #[test]
    fn test_ternary_shadow_membrane_dim() {
        let mut nav = SeptenaryNavigator::default();
        nav.run_cycle(0.4);
        let emb = nav.to_ternary_membrane(16, 0.1);
        assert_eq!(emb.len(), 16);
    }
}
