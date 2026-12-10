//! Packed 6-trit `Tryte` matching Tunguska's 6-trit word (`3^6 = 729` states, range `-364..=+364`).
//!
//! Stored in a compact `u16` (12 bits used, 2 bits per trit, little-endian trit order).

use crate::trit::Trit;
use core::fmt;

/// A 6-trit balanced-ternary word (`-364..=+364`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Tryte {
    /// 6 trits packed at 2 bits each: trit `i` at bits `[2*i .. 2*i+2]`.
    packed: u16,
}

impl Default for Tryte {
    fn default() -> Self {
        Self::ZERO
    }
}

impl Tryte {
    pub const LEN: usize = 6;
    pub const MIN_VALUE: i16 = -364;
    pub const MAX_VALUE: i16 = 364;
    /// All 6 trits = `Zero` (`0b01_01_01_01_01_01 = 0x0555`).
    pub const ZERO: Self = Self { packed: 0x0555 };

    /// Constructs a `Tryte` from 6 trits (index 0 = least significant trit).
    #[inline]
    pub const fn from_trits(trits: [Trit; Self::LEN]) -> Self {
        let mut packed: u16 = 0;
        let mut i = 0;
        while i < Self::LEN {
            packed |= (trits[i].to_bits() as u16) << (2 * i);
            i += 1;
        }
        Self { packed }
    }

    /// Unpacks into `[Trit; 6]` (index 0 = least significant trit), returning `None` if any 2-bit slot is `0b11`.
    #[inline]
    pub const fn try_to_trits(self) -> Option<[Trit; Self::LEN]> {
        let mut out = [Trit::Zero; Self::LEN];
        let mut i = 0;
        while i < Self::LEN {
            let bits = ((self.packed >> (2 * i)) & 0b11) as u8;
            out[i] = match Trit::from_bits(bits) {
                Some(t) => t,
                None => return None,
            };
            i += 1;
        }
        Some(out)
    }

    /// Unpacks into `[Trit; 6]` (index 0 = least significant trit), mapping reserved `0b11` to `Trit::Zero`.
    #[inline]
    pub const fn to_trits(self) -> [Trit; Self::LEN] {
        match self.try_to_trits() {
            Some(arr) => arr,
            None => [Trit::Zero; Self::LEN],
        }
    }

    /// Gets trit at position `idx` (`0..6`), returning `None` if out of bounds or reserved `0b11`.
    #[inline]
    pub const fn try_get(self, idx: usize) -> Option<Trit> {
        if idx >= Self::LEN {
            return None;
        }
        let bits = ((self.packed >> (2 * idx)) & 0b11) as u8;
        Trit::from_bits(bits)
    }

    /// Gets trit at position `idx` (`0..6`), mapping invalid `0b11` to `Trit::Zero`.
    #[inline]
    pub const fn get(self, idx: usize) -> Trit {
        match self.try_get(idx) {
            Some(t) => t,
            None => Trit::Zero,
        }
    }

    /// Constructs a `Tryte` from raw 12-bit packed representation, rejecting any `0b11` trit slot.
    #[inline]
    pub const fn from_raw_packed(packed: u16) -> Option<Self> {
        let candidate = Self {
            packed: packed & 0x0FFF,
        };
        match candidate.try_to_trits() {
            Some(_) => Some(candidate),
            None => None,
        }
    }

    /// Encodes an integer in `[-364, 364]` into a `Tryte`, returning `None` if out of range.
    pub const fn from_i16(mut val: i16) -> Option<Self> {
        if val < Self::MIN_VALUE || val > Self::MAX_VALUE {
            return None;
        }
        let mut trits = [Trit::Zero; Self::LEN];
        let mut i = 0;
        while i < Self::LEN {
            let mut rem = val % 3;
            val /= 3;
            if rem == 2 {
                rem = -1;
                val += 1;
            } else if rem == -2 {
                rem = 1;
                val -= 1;
            }
            trits[i] = match Trit::from_i8(rem as i8) {
                Some(t) => t,
                None => Trit::Zero,
            };
            i += 1;
        }
        Some(Self::from_trits(trits))
    }

    /// Decodes the `Tryte` to its signed integer value in `[-364, 364]`.
    pub const fn to_i16(self) -> i16 {
        let trits = self.to_trits();
        let mut acc: i16 = 0;
        let mut weight: i16 = 1;
        let mut i = 0;
        while i < Self::LEN {
            acc += (trits[i].as_i8() as i16) * weight;
            weight *= 3;
            i += 1;
        }
        acc
    }

    /// Trit-wise Kleene AND across all 6 trits.
    #[inline]
    pub const fn k_and(self, rhs: Self) -> Self {
        let a = self.to_trits();
        let b = rhs.to_trits();
        let mut out = [Trit::Zero; Self::LEN];
        let mut i = 0;
        while i < Self::LEN {
            out[i] = a[i].k_and(b[i]);
            i += 1;
        }
        Self::from_trits(out)
    }

    /// Trit-wise Kleene OR across all 6 trits.
    #[inline]
    pub const fn k_or(self, rhs: Self) -> Self {
        let a = self.to_trits();
        let b = rhs.to_trits();
        let mut out = [Trit::Zero; Self::LEN];
        let mut i = 0;
        while i < Self::LEN {
            out[i] = a[i].k_or(b[i]);
            i += 1;
        }
        Self::from_trits(out)
    }

    /// Trit-wise Tunguska XOR (`-a*b`) across all 6 trits.
    #[inline]
    pub const fn t_xor(self, rhs: Self) -> Self {
        let a = self.to_trits();
        let b = rhs.to_trits();
        let mut out = [Trit::Zero; Self::LEN];
        let mut i = 0;
        while i < Self::LEN {
            out[i] = a[i].t_xor(b[i]);
            i += 1;
        }
        Self::from_trits(out)
    }

    /// Trit-wise Kleene NOT across all 6 trits.
    #[inline]
    pub const fn k_not(self) -> Self {
        let a = self.to_trits();
        let mut out = [Trit::Zero; Self::LEN];
        let mut i = 0;
        while i < Self::LEN {
            out[i] = a[i].k_not();
            i += 1;
        }
        Self::from_trits(out)
    }

    /// Ripple-carry balanced-ternary addition, returning `(sum, carry_out)`.
    pub const fn add_with_carry(self, rhs: Self, mut carry: Trit) -> (Self, Trit) {
        let a = self.to_trits();
        let b = rhs.to_trits();
        let mut out = [Trit::Zero; Self::LEN];
        let mut i = 0;
        while i < Self::LEN {
            let (s, c) = a[i].full_add(b[i], carry);
            out[i] = s;
            carry = c;
            i += 1;
        }
        (Self::from_trits(out), carry)
    }
}

impl fmt::Display for Tryte {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let trits = self.to_trits();
        for t in trits.iter().rev() {
            write!(f, "{t}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_all_729_values() {
        for v in Tryte::MIN_VALUE..=Tryte::MAX_VALUE {
            let t = Tryte::from_i16(v).expect("in range");
            assert_eq!(t.to_i16(), v);
        }
        assert!(Tryte::from_i16(365).is_none());
        assert!(Tryte::from_i16(-365).is_none());
    }

    #[test]
    fn test_tryte_addition() {
        let a = Tryte::from_i16(123).unwrap();
        let b = Tryte::from_i16(-45).unwrap();
        let (sum, carry) = a.add_with_carry(b, Trit::Zero);
        assert_eq!(carry, Trit::Zero);
        assert_eq!(sum.to_i16(), 78);
    }

    #[test]
    fn test_invalid_0b11_packing_rejected() {
        // 0b11 in trit 0 should be rejected by from_raw_packed / try_get
        assert!(Tryte::from_raw_packed(0x0553).is_none());
        let valid = Tryte::from_raw_packed(0x0555).unwrap();
        assert_eq!(valid.try_get(0), Some(Trit::Zero));
        assert_eq!(valid.try_get(6), None);
    }
}
