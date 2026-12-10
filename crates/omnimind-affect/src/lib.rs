// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `omnimind-affect`: Native non-binary psychoaffective substrate (Dunker / Soler / Panksepp).
//!
//! Dual-track architecture:
//! - Numeric track (`f64`): continuous affect intensities and 28D vector (`AffectFrame28`).
//! - Verdict track (`Trit` / Kleene TUF/TRMU + `Tryte`):
//!   - `Pos (+1)` = active (`score > threshold`)
//!   - `Neg (-1)` = present & suppressed (`0 <= score <= threshold`)
//!   - `Zero (0)` = `TRMU` / absent from payload (never collapsed to `0.0` ambiguity)

use omnimind_ternary::{diagnose_7_channels, encode_trits_to_f32, Trit, Tryte};

/// Classifies an optional affect score into Kleene `Trit`:
/// `None` -> `Trit::Zero` (TRMU), `> threshold` -> `Trit::Pos`, else `Trit::Neg`.
#[inline]
pub fn classify_affect_trit(score: Option<f64>, threshold: f64) -> Trit {
    match score {
        None => Trit::Zero,
        Some(v) if !v.is_finite() => Trit::Zero,
        Some(v) if v > threshold => Trit::Pos,
        Some(_) => Trit::Neg,
    }
}

/// Solerian structural conjunction with constitutive absence (`product_neg_third`):
/// `k_and(a, k_and(b, k_not(c)))`.
#[inline]
pub const fn soler_product_neg_third(a: Trit, b: Trit, c: Trit) -> Trit {
    a.k_and(b).k_and(c.k_not())
}

/// Solerian passion verdict: `k_and(captured, k_not(didactic))`
/// (high didactic intensity reveals rather than captures).
#[inline]
pub const fn soler_passion_verdict(captured: Trit, didactic: Trit) -> Trit {
    captured.k_and(didactic.k_not())
}

/// Dunker Level-5 ethical variable: `presente` (`Pos`), `potencial` (`Zero`), `ausente` (`Neg`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EthicalState {
    Presente,
    Potencial,
    Ausente,
}

impl EthicalState {
    #[inline]
    pub const fn to_trit(self) -> Trit {
        match self {
            Self::Presente => Trit::Pos,
            Self::Potencial => Trit::Zero,
            Self::Ausente => Trit::Neg,
        }
    }
}

/// Packs 18 basal affects + 12 Solerian affects + 6 header flags into 6 `Tryte`s (36 trits).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PsychoAffectiveTrytes {
    pub basal: [Tryte; 3],
    pub soler: [Tryte; 2],
    pub header: Tryte,
}

impl PsychoAffectiveTrytes {
    pub fn pack(basal_18: &[Trit; 18], soler_12: &[Trit; 12], header_6: &[Trit; 6]) -> Self {
        let b0 = Tryte::from_trits([
            basal_18[0],
            basal_18[1],
            basal_18[2],
            basal_18[3],
            basal_18[4],
            basal_18[5],
        ]);
        let b1 = Tryte::from_trits([
            basal_18[6],
            basal_18[7],
            basal_18[8],
            basal_18[9],
            basal_18[10],
            basal_18[11],
        ]);
        let b2 = Tryte::from_trits([
            basal_18[12],
            basal_18[13],
            basal_18[14],
            basal_18[15],
            basal_18[16],
            basal_18[17],
        ]);
        let s0 = Tryte::from_trits([
            soler_12[0],
            soler_12[1],
            soler_12[2],
            soler_12[3],
            soler_12[4],
            soler_12[5],
        ]);
        let s1 = Tryte::from_trits([
            soler_12[6],
            soler_12[7],
            soler_12[8],
            soler_12[9],
            soler_12[10],
            soler_12[11],
        ]);
        let hdr = Tryte::from_trits(*header_6);
        Self {
            basal: [b0, b1, b2],
            soler: [s0, s1],
            header: hdr,
        }
    }

    /// Projects the 18+12+6=36 trits into a normalized `float32[target_dim]` membrane vector.
    pub fn to_membrane_embedding(&self, target_dim: usize) -> Vec<f32> {
        let mut trits = Vec::with_capacity(36);
        for t in &self.basal {
            trits.extend_from_slice(&t.to_trits());
        }
        for t in &self.soler {
            trits.extend_from_slice(&t.to_trits());
        }
        trits.extend_from_slice(&self.header.to_trits());
        encode_trits_to_f32(&trits, target_dim, true)
    }
}

/// Diagnoses the 7 Panksepp affective systems (`SEEKING, RAGE, FEAR, LUST, CARE, PANIC, PLAY`)
/// using Hamming `[7,4,3]` syndrome localization (`0 = healthy`, `1..=7 = 1-based faulty system`).
#[inline]
pub fn diagnose_panksepp_7(system_faults: &[bool; 7]) -> (u8, Option<usize>) {
    let diag = diagnose_7_channels(system_faults);
    (diag.syndrome, diag.faulty_channel)
}

/// Extracts a flat `Vec<f64>` of length 28 from either a raw 28-element slice or
/// clamps/pads to 28, fixing the `rust_fallback_28d` `dict`-vs-`list` contract bug.
pub fn normalize_affect_frame_28d(raw: &[f64]) -> Vec<f64> {
    let mut out = vec![0.0f64; 28];
    let n = raw.len().min(28);
    for i in 0..n {
        let v = raw[i];
        out[i] = if v.is_finite() { v } else { 0.0 };
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_soler_kleene_and_tryte_pack() {
        assert_eq!(classify_affect_trit(None, 0.15), Trit::Zero);
        assert_eq!(classify_affect_trit(Some(0.4), 0.15), Trit::Pos);
        assert_eq!(classify_affect_trit(Some(0.05), 0.15), Trit::Neg);

        // Constitutive absence: a=T, b=T, c=F -> T; c=T -> F; c=U -> U
        assert_eq!(
            soler_product_neg_third(Trit::Pos, Trit::Pos, Trit::Neg),
            Trit::Pos
        );
        assert_eq!(
            soler_product_neg_third(Trit::Pos, Trit::Pos, Trit::Pos),
            Trit::Neg
        );
        assert_eq!(
            soler_product_neg_third(Trit::Pos, Trit::Pos, Trit::Zero),
            Trit::Zero
        );
        assert_eq!(soler_passion_verdict(Trit::Pos, Trit::Neg), Trit::Pos);

        let packed =
            PsychoAffectiveTrytes::pack(&[Trit::Pos; 18], &[Trit::Zero; 12], &[Trit::Neg; 6]);
        let emb = packed.to_membrane_embedding(64);
        assert_eq!(emb.len(), 64);
    }

    #[test]
    fn test_panksepp_7_syndrome_and_frame28() {
        let mut faults = [false; 7];
        faults[2] = true; // FEAR
        assert_eq!(diagnose_panksepp_7(&faults), (3, Some(2)));
        assert_eq!(normalize_affect_frame_28d(&[0.5, f64::NAN]).len(), 28);
    }
}
